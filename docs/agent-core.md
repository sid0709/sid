# One agent core: a heavy harness and thin browsers (plan)

(Written 2026-12-14 for the owner, from `feat/stabilize-agent-loop` at 082ad6e (1.48.0) and `sid-harness` 0.3.1 as published (7c40457), checked out at abc647b. English, like the other docs; the owner reads Korean, so an agent that works from this plan reports to the owner in Korean. Where this plan and `docs/full-agent-harness.md` differ on where code lives, this plan wins.)

## 0. In one page

**The owner's direction (2026-12-14).** Sid has four agent views:

- on the desktop, the panel (the simple Sid) and Full Agent;
- on the iPhone, the simple Sid and the full agent mode (Android is not planned yet: the owner asked for iOS only, 12-14).

All four are one agent. `sid-harness` holds as much of the agent as it can. "Heavy" means that everything the agent decides is decided there, not that it gets slower. Each browser holds as little as it can, so that no part of the agent is written twice.

**The rule.** What decides what the agent does lives in the harness. Only what needs the platform lives in a browser: page input and output, real input events, pictures, model programs that run on the computer, storage and the screens. The test for any piece of code: if it would have to be written again in Swift or Kotlin, it belongs in the harness.

**Why now.** The only working engine is the desktop's. The phones' agent screens are demos with no engine behind them, so nothing has to be moved off the phones. About 4,500 lines of the desktop's agent decide what the agent does, yet sit outside the harness. Each phone would otherwise need its own copy of them.

**The owner's decisions** are in §8.

## 1. Where the agent is today

### 1.1 Inventory

Lines of code, without tests:

| Where | Lines | What it is |
|---|---|---|
| `sid-harness` (its own repository, crates.io 0.3.1) | about 27,300 | The step loop (observe, plan, act, verify), route and intake, the OpenRouter client, the thread, the grants, the vault rules and the records. Its ports are already small: `Model`, `Decider`, `Search`, `Browser` (`observe`, `act`) and `ToolPort` (`src/ports.rs`, `src/engine/tools.rs`). |
| `crates/desktop/src/sidebar/agent` | about 8,200 | Everything between the window and the harness. About 4,500 lines of it decide what the agent does and move in H2 (§2.3). The rest is the CEF `Browser` port (about 3,100 lines) and the desktop's own pieces. Most of the port's logic moves too, in H3. |
| `crates/agent-home` | about 10,300 | Full Agent's GPUI views, with a view model of their own (`src/model.rs`). Since 2026-12-16 (1.77.0) the crate draws the harness's snapshots and `mission::board`, sends the harness's intents, and has no view model: `full-agent-harness.md` §12. |
| `apps/ios/SID/UI/Agent` | about 7,500 (Swift) | The agent screens, a demo. They say of themselves that nothing in them talks to the Rust core or to the agent harness yet. The simple Sid (`UI/Sid`) answers in a local mode with no model. |
| `apps/android/.../browser/agent` | about 5,100 (Kotlin) | The same screens, also a demo. |
| `crates/mobile-bridge` | about 8,800 | UniFFI to both phones: tabs, session, library, sync and shields. No agent and no harness. Swift and Kotlin already implement Rust traits through it (`#[uniffi::export(with_foreign)]` in `sync.rs` and `sync/account_client.rs`). |
| `crates/engine-cef/src/automation/page.js` | 465 (JS) | How the agent reads a page and finds its controls. It is plain DOM code, although it lives in the CEF adapter. |

### 1.2 What is, or would be, written twice

1. **The agent logic outside the harness.** The `conduct` flow, the question loop, the talk route, the web search, the decision model and the drawing route are desktop code. Each phone would need its own copy in Swift and in Kotlin.
2. **The view model.** It is kept by hand three times:
   - `agent-home/src/model.rs`: `Mission`, `MissionPhase`, `MissionStep`, `TodayItem`, `QuestionSpec`;
   - `AgentModel.swift`: `AgMission`, `AgPhase`, `AgStep`, `AgTodayItem`, `AgAsk`;
   - `AgentModel.kt`: `Mission`, `Phase`, `StepS`, `TodayItem`, `Ask`.
3. **Page reading.** There is `page.js` in the CEF adapter. The harness's own test browser reads pages with a smaller script of its own (`tests/browser/browser.mjs`: headings, text, links, buttons and inputs). The phones would need a third.
4. **Two agents on one platform.** Until 082ad6e, Full Agent had its own run, thread and event pump above the shared harness. Its thread was never reset, so a stopped mission's words became the next mission's milestones, and it worked worse than the panel. The details are in `full-agent-harness.md` (C5, the 2026-12-14 update). That was this plan's problem at a smaller scale.

### 1.3 What is right already

- The harness's ports are small and name no browser and no provider.
- The phones already take their shared state from Rust. `docs/architecture.md`: "Rust owns the order and selection of tabs and the saved state; each tab keeps its OS-managed web view". The agent will follow the same rule.
- mobile-bridge has already shown both directions of the FFI: Swift and Kotlin call Rust, and Rust calls Swift and Kotlin objects (`with_foreign`).

## 2. The boundary

### 2.1 What the harness owns

- **The mission:**
  - its state;
  - its thread (one per chat or mission);
  - its store (an event log and a snapshot);
  - resuming it.
- **The conductor:**
  - route, intake, the web search, talk, apps, pictures the person asks for, and browse;
  - the summary of a long thread;
  - how a run ended, and its records.
- **The question loop:** the loop around `Agent::step`, with questions, waits, handoffs, offers to keep answers, and the yes-or-no facts. That is today's `execution.rs`.
- **The protocol to the views:** intents in, snapshots and numbered events out (§3.2). One translation of run events serves every view.
- **Pages, through the page port (§3.3):**
  - the page script, the page map and the marks on pictures;
  - the waits and checks, the research pages and the run's tab set;
  - the Read-only rule and the gate of unattended runs;
  - typing vault values and filling file controls;
  - Markdown for pasting.
- **Models:**
  - the HTTP clients: OpenRouter, OpenAI and a server of the person's own;
  - the decision model and the search;
  - the watchdog, the retries and the cache marks.
- **Tools:** the catalog, the protocol of connected tools, the clock, the site-call script, and the grants.

### 2.2 What each browser owns

- **The page port (§3.3):** run the page script, take a picture, send real input, navigate, the tab primitives, set files, and fetch with the page's own session.
- **The host port (§3.4):** where data is kept, secret values by key, notifications, and the person's history and bookmarks.
- **Desktop only:** the model programs of the plans (Claude, ChatGPT), which run on the computer.
- **Settings:** the settings screens, and turning the profile's settings into the harness's options. That is a small mapping, in `browser-core`, which both platforms already share.
- **The views:** drawing snapshots (GPUI, SwiftUI, Compose), turning taps and typing into intents, and the previews of tabs.

### 2.3 Where each desktop file goes

| Today (`crates/desktop/src/sidebar/agent/…`) | Lines | Goes to |
|---|---|---|
| `conduct.rs`, `conduct/{browser_run,history,ending,steps,unattended}.rs` | 1,323 | harness, `mission/conduct` |
| `execution.rs` | 412 | harness, `mission/drive` |
| `talk.rs` | 376 | harness, `mission/talk` |
| `search.rs` | 322 | harness, beside `start/lookup` |
| `decisions.rs` | 410 | harness, `llm` (the decision model's client) |
| `pictures.rs` (a picture the person asks for) | 289 | harness, `mission/picture` |
| `chat.rs` | 171 | harness: the wrapper goes, and `history/thread` stays |
| `event.rs` | 142 | split: the view half becomes `mission/protocol`; the page half becomes the page port |
| `guard.rs` | 48 | harness, `mission/host` |
| `watch.rs` | 441 | split: the watchdog goes to the harness; the plans' programs stay on the desktop |
| `options.rs` | 410 | split: the run's options go to the harness; the reading of Sid's settings goes to `browser-core` |
| `tools.rs`, `tools/{browser_data,site}.rs` | 604 | split: the catalog, the clock and the site script go to the harness; history and bookmarks come through the host port |
| `browser.rs`, `browser/{actions,actions/port,research,markdown,vault,unattended,profile}.rs` | 2,409 | mostly harness (`see`, `act`) in H3, over the page port; the CEF calls stay |
| `tabs.rs` | 513 | split: the run's tab set goes to the harness; tab groups and the strip stay |
| `scheduled.rs` | 141 | split: the unattended run goes to the harness; the scheduler stays in the app |
| `input.rs`, `sight.rs` | 204 | stay: CDP key events and parked pages. The rule in `sight.rs` moves to the harness, and "is the page parked" becomes a page-port answer |

Outside that folder:

- `sidebar/full_view.rs` and `sidebar/events.rs` become views of the harness's snapshot.
- `engine-cef/src/automation/page.js` becomes the harness's, and engine-cef runs it.
- `agent-home` uses the harness's protocol types in place of its own view model. Done 2026-12-16 (1.77.0, `full-agent-harness.md` §12).

Targets, as estimates:

- After H2, the desktop's agent folder is the CEF port, the plans' programs and the settings mapping, about 3,700 lines.
- After H3, it is the CEF page primitives and the plans' programs, about 1,500 lines.

## 3. Target architecture

### 3.1 Layers

```
 Views (each platform draws and sends)
   desktop: the panel, Full Agent (GPUI)   iOS: simple, full (SwiftUI)   Android: simple, full (Compose)
        │ Intent                                    ▲ snapshot · numbered events
        ▼                                           │
 sid-harness ┌──────────────────────────────────────┴──────────────────────────────────┐
             │ mission: protocol · store (event log, snapshot) · host (one thread per    │
             │   mission, slots, watchdog, crash guard) · conduct (route, intake,        │
             │   search, talk, pictures, browse) · drive (questions, waits, handoffs)    │
             │ engine · start · see · act · llm · history · person · learned · record    │
             │ ports: Page · Host · Model (with Decider, Search) · ToolPort              │
             └───────────────▲──────────────────────────────┬──────────────────────────┘
                     answers │                              │ script · picture · input · navigate ·
                             │                              ▼ tabs · files · session fetch
 Platform    ┌───────────────┴──────────────────────────────────────────────────────────┐
 (thin)      │ desktop: CEF and CDP     iOS: WKWebView     Android: WebView              │
             │ host services: storage, keychain, notifications, history and bookmarks   │
             │ desktop only: the plans' model programs (Claude, ChatGPT)                 │
             └───────────────────────────────────────────────────────────────────────────┘
```

The desktop links the harness directly. The phones reach it through mobile-bridge (UniFFI): the views call into Rust, and the page and host ports are Swift or Kotlin objects that Rust calls.

### 3.2 The mission protocol

What a view sends:

```rust
// sid-harness/src/mission/protocol.rs (new)
pub enum Intent {
    Start { goal: String, context: Vec<Attachment> },  // an attachment: a page the person gave
    Say { mission: MissionId, text: String },          // steers the run (today Command::Message)
    Answer { mission: MissionId, ask: AskId, answer: AskAnswer }, // a choice, Other text,
                                                       // allow or not, a secret by key, or skip
    Continue { mission: MissionId },                   // after a handoff
    Keep { mission: MissionId, offer: OfferId, keep: bool },
    Stop { mission: MissionId },
    Resume { mission: MissionId },
}
```

What a view receives:

- `MissionSnapshot`, the whole mission;
- `MissionEvent { seq, mission, change }`, numbered changes.

The fields are those of `Mission` and `RunEvent` in `full-agent-harness.md` §4.2 and §4.4, now in the harness, with no platform types:

- pictures are JPEG bytes or file paths, not `Arc<RenderImage>`;
- pages are a `PageId(u64)` the platform gives, not `browser_core::TabId`;
- moments are Unix milliseconds;
- the thread is the harness's `sid_harness::thread::Thread`.

The rules:

- **A view never decides what an answer means.** It sends the ask's id and the person's choice. The harness turns it into the run's command. Today the desktop does that in `answer_agent`, `give_ask_answer` and `answer_fact`.
- **Typed text follows one rule in every view** (`full-agent-harness.md` §3.3). It steers the run; it never answers a question by itself.
- **The default context is an attachment, not a branch.** The panel attaches its tab as a chip, and Full Agent attaches nothing (`full-agent-harness.md` §3.0).
- **Swift and Kotlin get the protocol's types generated by UniFFI** through mobile-bridge, and the hand-kept view models go. `agent-home` uses the Rust types directly.

### 3.3 The page port

```rust
// sid-harness/src/ports.rs (new trait; `Browser` becomes harness code over it)
pub trait Page: Send {
    /// Runs the harness's page script in an isolated world of the page and returns its JSON.
    fn script(&self, page: PageId, operation: &str, args: Value) -> Result<Value, PortError>;
    /// A JPEG of the page's viewport, or why there is none (a hidden page).
    fn picture(&self, page: PageId) -> Result<Picture, PortError>;
    /// Mouse, key, typed text or a paste, as real input where the platform has it.
    fn input(&self, page: PageId, input: Input) -> Result<(), PortError>;
    fn navigate(&self, page: PageId, to: Navigation) -> Result<(), PortError>;
    /// Address, title, back and forward, loading, the last load failure, parked or on screen.
    fn state(&self, page: PageId) -> Result<PageState, PortError>;
    fn tabs(&self) -> Result<Vec<TabInfo>, PortError>;
    /// Open (in the background or in front), switch to, or close a tab.
    fn tab(&self, action: TabAction) -> Result<PageId, PortError>;
    fn files(&self, page: PageId, target: FileTarget, files: Vec<PathBuf>) -> Result<(), PortError>;
    /// A request sent with the page's own cookies and storage (today's site tool).
    fn session_fetch(&self, page: PageId, request: SiteRequest) -> Result<SiteResponse, PortError>;
}
```

- **One page script.** The harness ships today's `page.js` and passes it in `script`. Each platform runs it in an isolated world:
  - the desktop with CDP `Runtime.evaluate`;
  - iOS with `callAsyncJavaScript` in a `WKContentWorld`;
  - Android with `evaluateJavascript`.

  Every platform gets the same page map, and the harness's tests run the real script.
- **`observe` and `act` become harness code.** Today the engine calls them through `ports::Browser`. They become harness code over `Page`: the look, the map, the marks, the waits, the checks, the research pages and the run's tabs. The desktop's `TabBrowser` (about 2,400 lines) moves with them.
- **Input differs by platform.**
  - The desktop sends real events through CDP.
  - Android can send events through the web view itself.
  - iOS cannot: WKWebView takes only script events (`isTrusted` is false), and some sites refuse those.

  The port says what input it has. The harness plans around it: it prefers the page's own controls, and otherwise hands the step to the person.

### 3.4 The host port

```rust
pub trait Host: Send {
    /// Where missions, runs and threads are kept.
    fn data_dir(&self) -> PathBuf;
    /// A vault value, typed by its key and never shown to a model.
    fn secret(&self, key: &str) -> Option<Zeroizing<String>>;
    /// The person's own history and bookmarks, for the tools that read them.
    fn browser_data(&self, ask: DataAsk) -> Result<Value, PortError>;
    /// Needs you, done or failed.
    fn notify(&self, notice: Notice);
}
```

What a vault value may be used for is the harness's rule (`person/vault`). Only where the values are kept belongs to the platform.

### 3.5 Model transports

- **Keys and own servers.** For keys (OpenRouter, OpenAI) and a model server of the person's own, the harness has HTTP clients that are the same on every platform. The harness has `llm/openrouter` today; the desktop's other calls on a key move beside it.
- **Plans (Claude, ChatGPT).** Each plan runs its own program on the computer. That is a desktop transport behind `ports::Model`. The phones use a key or a server.
- **The rest is shared.** The watchdog, the retries and the cache marks belong to the harness, for every transport.

### 3.6 The phones

- **What the bridge exposes.** mobile-bridge exposes a `MissionHost` object: `send(Intent)`, `snapshot(MissionId)` and a listener (a foreign trait) that receives the numbered events.
- **The ports.** Swift and Kotlin implement `Page` and `Host` as foreign traits, as `sync.rs` does today.
- **Threads.** The harness runs each mission on its own thread, as on the desktop. A port call hops from that thread to the main thread for WebKit or the web view, and waits for the answer. The harness never calls a port on the main thread, so nothing can deadlock.
- **iOS limits.** iOS suspends an app soon after it leaves the screen. A mission that is cut off becomes Interrupted and is resumed later (`full-agent-harness.md` §4.3). Each step's picture is a JPEG of the viewport kept on disk, not in memory.
- **Later, not planned here.** The iPhone's design shows remote missions. With one protocol and one store, a mission that runs on the Mac could be followed from the phone through sync.

### 3.7 Heavy, not slow

- **In process.** There is no server and no IPC: the harness is linked into the desktop app, and it is a static library on the phones.
- **Few, large calls across the FFI.** Each look is one `script` call and one `picture`, and each action is one `input`. Pictures cross as bytes. Views get numbered changes, not whole snapshots.
- **The same threads.** The ports stay synchronous, with one thread per run, and no async runtime is added for this.
- **Speed work reaches every platform at once.** That includes the cache marks, the reads out of sight that go out together, and the decision model's checks.
- **Measured.** `packaging/agent_runs.py` measures before and after every package. A move must not add a model call or time to a step.

### 3.8 The run protocol (H2.4)

A run is one leg of a mission. The conductor carries out one request on a thread of its own: the route, the intake, the
web search, then talk, the connected apps, a picture or the browser, and the question loop. Today it speaks to the
window through one channel of the desktop's `Event`, which mixes three things. H2.4 separates them, and each becomes a
harness type or trait.

| What | Today (desktop) | After H2.4 |
|---|---|---|
| What the run tells the person | 15 `Event` variants (Progress, Action, Status, Note, Resources, Plan, Question, Awaiting, Resumed, Paused, Proposals, Fact, Picture, Draft), which the window turns into a `Change` (`mission.rs` `change_of`) | `Told`, which `Told::change(leg)` makes the `Change` of: every platform records the same changes. The window's other readers (background and scheduled runs) read `Told` too |
| What the person tells the run | the desktop's `Command` | `mission::RunCommand` (the same five) |
| What the run asks of the browser and the window | `Event` requests with a reply channel: page, navigation, tabs, tab state, session, browser data, research tabs | `RunBrowser`: the step port (`ports::Browser`) and what the question loop does around a step. `RunHost`: what the run tells, the page in view, a browser for the run. How a request reaches the page stays the desktop's until H3 |

```rust
/// What a run tells the person while it works.
pub enum Told {
    Progress(String),
    Action(String),
    Status(Option<String>),
    Note { text: String, detail: String },
    Resources(Vec<ResourceEvent>),
    Plan(Milestones),
    Question(Question),
    Awaiting(String),
    Resumed,
    Paused(String),
    Proposals(Vec<Proposal>),
    Fact(String),
    Picture(PathBuf),
    Draft(DraftNote),
}

/// Where a run, its web search and its watched model calls tell what they do, from any thread.
#[derive(Clone)]
pub struct Teller(Arc<dyn Fn(Told) + Send + Sync>);

/// The browser a run works in.
pub trait RunBrowser: Browser {
    fn check(&self) -> Result<(), String>;          // stopped, or the run's tab is gone
    fn wait(&self, duration: Duration) -> Result<(), String>;
    fn open(&mut self, url: &str) -> Result<(), Error>;
    fn shows(&self, url: &str) -> bool;
    fn hide_cursor(&self);
    fn release_pickers(&mut self);
    fn keep_secret(&self, key: &str, value: &str);
    fn focus_survey(&mut self, focus: Vec<f64>);
}

/// What a run asks of the platform it runs in.
pub trait RunHost: Send + Sync {
    fn teller(&self) -> Teller;
    /// The page the person has open as they ask: its address and title.
    fn page_in_view(&self) -> Option<(String, String)>;
    fn browser(&self, tabs: bool) -> Box<dyn RunBrowser>;
}
```

The run's input (`options.rs`) splits the same way:

- **`RunOptions`** (`conduct::options`) is the data: the model of each role (`Models`), the language, the person's
  profile, read only, the limits of an unattended run and the download folder.
- **`Clients`** is a trait that makes the clients: a model's client, the driving model's client, a key's OpenRouter
  client, the decision model, the router, the web search and who draws.
  - The desktop implements it with its provider settings and the plans' programs (`Engine`, `CliDecider`).
  - A phone implements it with a key or a server of the person's own.

What stays on the desktop after H2.4:

- making the job from the app's settings (`agent.rs` `job`);
- the `Clients`, `RunHost` and `RunBrowser` implementations (`TabBrowser` on CEF);
- the tool catalog and its dispatch (H2.5);
- the plans' programs.

## 4. The parts, and the rules settled while they were built

This page names the parts of the move by letter: **H0** one agent on the desktop, **H1** the mission protocol and core
in the harness, **H2** the conductor in the harness, **H3** one page script and the page port, **H4** the iPhone. All
are built. The steps and their commits are in this file's git history.

- **Typed words.** The one rule for words typed in the composer is the panel's. With no run going on, they begin one. Otherwise they answer the run's first open question that is not for a detail, or they steer the run. A question for a detail is answered in its own field. A decision is answered by its buttons. A view whose composer serves as a question's field, as Full Agent's does for a detail, sends an `Answer` itself.
- **Private questions.** One change came from Full Agent: typed words never answer a private question that has no name in the vault, since the run would read them. The person enters such a value on the page and continues.
- **A scheduled run's site rule and gate stay in `browser-core`,** the shared Rust core the phones reach through
  `mobile-bridge`, so nothing of them is written twice. The harness asks them through `RunHost::on_sites` and the
  platform's `RunBrowser`.
- **Real input.** On a platform without it, a step is done by script events; what those cannot do (a drag, a file
  picker) goes to the person.

## 5. How this fits the Full Agent plan

The questions, their answers and how answers are routed are the harness's protocol (§3.2). The cards and the workspace
are each platform's views of it: `full-agent-harness.md` §4.12 lists one set of cards for both desktop views, and each
phone draws the same kinds.

## 6. How it is tested (no app control)

- **The harness:**
  - a scripted model, a fake page and a fake host for every route;
  - the view-parity test;
  - `reduce` tests with the edge cases: a repeated sequence number, an answer to a closed question, a finish while waiting;
  - the real page script under Chromium (`tests/browser`).
- **mobile-bridge:** Rust tests of `MissionHost` with fake ports. The apps' unit tests cover the port adapters and the generated types.
- **The desktop:** the unit tests, and the owner's checks by hand.
- **Every change to the loop:** runs measured before and after with `packaging/agent_runs.py`.

## 7. Risks

1. **Slower releases.** With most of the agent in the harness, a change to the agent waits for a harness release before it reaches `main`. A branch builds against the sibling checkout meanwhile (§8, decision 1), so only the merge waits.
2. **A harness that is no longer general.** The harness's README says the host supplies the browser and the model. Sid's settings, the data behind its tools and the plans' programs stay behind ports or in `browser-core`. Otherwise the harness becomes Sid's app crate under another name.
3. **Moves that change behavior.** Move code as it is, one package per series of commits, with the tests green at each commit, and measure the runs.
4. **Threads on iOS.** A port called on the main thread deadlocks, so the rule of §3.6 holds everywhere.
5. **What a phone can do.** Script-only input and short background time limit phone missions. Some missions stay on the desktop, or later run on the Mac and are followed from the phone.
6. **Two repositories.** A harness change and the app change that uses it land in that order: the harness first (released, or on the sibling path), then the app.

## 8. Decisions for the owner

The first three were made on 2026-12-14.

1. **How the app picks up harness changes.** A branch builds against the sibling checkout while the harness change it needs is not published: a `sid-harness = { path = "../sid-harness" }` line in the root `Cargo.toml`'s `[patch.crates-io]`, as the harness's README suggests. `main` builds only the published release, pinned in `Cargo.lock`. AGENTS.md (Dependencies) has the steps. `packaging/harness_pin.py` checks `main`, and CI runs it on every pull request into `main`. The other choices were to publish a release for every agent change, or to bring the harness into the `sid` workspace.
2. **Which phone first.** iOS, then Android: the iPhone release is under way. On 12-14 the owner narrowed it: iOS only for now, no Kotlin yet.
3. **iOS without real input.** The iOS page port sends script events. A step that needs real input is handed to the person (§3.3).
4. **An agent that acts on pages in code** was accepted in principle on 2026-12-08, with a trial to decide whether to go
   ahead. The trial was not done. Today only requests made with the profile's logins run as a script (`act/repl` in the
   harness).
