# One agent core: a heavy harness and thin browsers (plan)

(Written 2026-12-14 for the owner, from `feat/stabilize-agent-loop` at 082ad6e (1.48.0) and `sid-harness` 0.3.1 as published (7c40457), checked out at abc647b. English, like the other docs; the owner reads Korean, so an agent that works from this plan reports to the owner in Korean. Where this plan and `docs/full-agent-harness.md` differ on where code lives, this plan wins.)

## 0. In one page

**The owner's direction (2026-12-14).** Sid has four agent views:

- on the desktop, the panel (the simple Sid) and Full Agent;
- on the iPhone, the simple Sid and the full agent mode (Android is not planned yet: the owner asked for iOS only, 12-14).

All four are one agent. `sid-harness` holds as much of the agent as it can. "Heavy" means that everything the agent decides is decided there, not that it gets slower. Each browser holds as little as it can, so that no part of the agent is written twice.

**The rule.** What decides what the agent does lives in the harness. Only what needs the platform lives in a browser: page input and output, real input events, pictures, model programs that run on the computer, storage and the screens. The test for any piece of code: if it would have to be written again in Swift or Kotlin, it belongs in the harness.

**Why now.** The only working engine is the desktop's. The phones' agent screens are demos with no engine behind them, so nothing has to be moved off the phones. About 4,500 lines of the desktop's agent decide what the agent does, yet sit outside the harness. Each phone would otherwise need its own copy of them.

**The order** (§4). Each package keeps the desktop working, so the work can stop after any of them.

| Package | What | State |
|---|---|---|
| H0 | One agent on the desktop: Full Agent is a view of the panel's chats | done (082ad6e) |
| H1 | The mission protocol and core in the harness; the desktop's views draw its snapshots | done (H1.1 to H1.4); H2 next |
| H2 | The conductor (route, intake, search, talk, pictures, browse, the question loop) into the harness | done (H2.1 to H2.6); the measure after waits for runs on the new build |
| H3 | One page script and a small page port; reading and acting on pages in the harness | done (H3.1 to H3.5); the measure after waits for runs on the new build; H4 next |
| H4 | iOS: mobile-bridge exposes the missions, and the iPhone app implements the ports and draws them (Android not yet) | in progress (H4.1 to H4.5 and H4.6's test done; the owner's iPhone run is left) |

**The owner's decisions** are in §8. All three were made on 2026-12-14, so H1 can start.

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
- **iOS limits.** iOS suspends an app soon after it leaves the screen. A mission that is cut off becomes Interrupted and is resumed later (`full-agent-harness.md` WP1.3). Each step's picture is a JPEG of the viewport kept on disk, not in memory.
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

## 4. Work packages

**H0 One agent on the desktop (done, 082ad6e, 1.48.0).** A Full Agent mission is the panel's chat of a tab of its own. There is one start, one event pump and one set of answer paths.

**H1 The mission protocol and core in the harness (L).**

- `sid-harness/src/mission/{protocol,reduce,store,host}.rs` holds:
  - the types of §3.2;
  - a pure `reduce` from events to the snapshot;
  - the store: the event log and the snapshot, written atomically, in the host's data folder;
  - `MissionHost`: one thread per mission, the slots, the crash guard and the watchdog.
- The desktop's two views draw snapshots and send intents. `sidebar/full_view.rs` and `sidebar/events.rs` shrink to views.
- This takes in `full-agent-harness.md` WP1.1, WP1.2 and the rest of WP1.5.

*Done when:* a harness test drives one scripted mission through the intents of either view and gets the same commands and the same snapshot (the view-parity test), and the desktop's tests pass.

H1 lands in four steps:

| Step | What | State |
|---|---|---|
| H1.1 | `sid-harness/src/mission`: `protocol` (changes, snapshot, intents, run commands), `reduce` (`MissionSnapshot::apply`) and `intend`, with the vault as a port (`MissionVault`). 26 tests. | done: `sid-harness` 2831f8d |
| H1.2 | The store (event log and snapshot, written atomically) and `MissionHost`: it numbers changes, applies them, keeps them, tells its listeners, and turns intents into run commands. Slots, the crash guard and the watchdog need the run threads, so they come with H2. | done: `sid-harness` 63a6c2f |
| H1.3 | The desktop builds the sibling harness (AGENTS.md, Dependencies). Each panel chat keeps a `MissionSnapshot`, fed by one translation of run events in `poll_chat_run`. Every intent of both views goes through `intend`, with a `MissionVault` over `memory-vault`. A desktop test shows that the two views' inputs give the same intents. | done: 58b0f3a (1.51.0), on `sid-harness` 63a6c2f through the sibling patch |
| H1.4 | Both views draw the mission's changes, never the run's own events: one `show_change` draws each change in the panel and, for its mission, the Full Agent. A question answered in one view closes in the other. | done: 58b8ba0 (1.53.0) |

What H1 leaves for later:

- **The views' own models.** Each view keeps its own render model (the panel's lines and cards, Full Agent's AgentHome model), but now fills it only from the mission's changes. A phone draws the same changes into its own.
- **Where chats are kept.** The panel still keeps its chats in `agent-chats`. Keeping them as missions in a `MissionStore` would let a chat and a mission be read back as one thing. It belongs with resume (WP1.3), in H2.
- **Two gaps of the Full Agent.** It does not yet show words typed for its mission in the panel, nor a slow call's status. Neither changes what the run is told.

The rules that H1.1 settled:

- **Typed words.** The one rule for words typed in the composer is the panel's. With no run going on, they begin one. Otherwise they answer the run's first open question that is not for a detail, or they steer the run. A question for a detail is answered in its own field. A decision is answered by its buttons. A view whose composer serves as a question's field, as Full Agent's does for a detail, sends an `Answer` itself.
- **Private questions.** One change came from Full Agent: typed words never answer a private question that has no name in the vault, since the run would read them. The person enters such a value on the page and continues.

**H2 The conductor into the harness (L).**

- Move these into the harness: `conduct`, `execution`, `talk`, `search`, `decisions`, `pictures`, `chat`, `guard`, the watchdog half of `watch`, the run halves of `options` and `scheduled`, and the generic tools (§2.3).
- Move code as it is. The AGENTS.md rule for splits holds for moves too: only paths change.

*Done when:*

- the desktop's agent folder holds only the CEF port, the plans' programs and the settings mapping;
- a harness test runs route, intake, browse and answer with a scripted model and a fake page;
- runs measured before and after show no extra model call and no slower step.

H2 lands in six steps. The order comes from what each file needs of the desktop:

- the person's language (`locale`), now behind the harness's `words`;
- the provider settings (`agent_settings`);
- the clock tool (the `time` crate's local zone);
- `memory-vault`, which depends on the harness itself, so it stays behind ports;
- `engine-cef`'s page types, which go with H3;
- GPUI's images.

| Step | What | State |
|---|---|---|
| H2.1 | The words a run says and its diagnostics (`sid_harness::words`, which the app sets at start); the chat's thread handle (`chat`), the run's `ending.json` (`ending`) and the guard of a run's thread (`mission::guarded`), moved as they were | done: `sid-harness` 9735afe, app 6e2793d (1.53.1) |
| H2.2 | The clock tool, with the person's UTC offset read at start (`tools::clock`); the decision model's client (`decisions`), which is given whose key it is and the key in place of the app's settings; and where a run starts, from what the search found (`sites`). The plans' programs stay on the desktop | done: `sid-harness` 05cc292, app e187863 (1.53.2) |
| H2.3 | Talk (`mission::talk`) and the drawing route (`mission::picture`: the call and the file; the app keeps who draws on its settings and the GPUI image) | done: `sid-harness` 5ff8085, app 222690a (1.53.3) |
| H2.4.1 | The run protocol (§3.8): `Told`, its change of the mission and the `Teller`. The app sends `Event::Told` in place of the 14 variants it replaced (a picture's image goes ahead of it as `Event::Shown`), and passes `RunCommand` to the run | done: `sid-harness` fe0908c, app 81162cd (1.53.4) |
| H2.4.2 | The watchdog (`conduct::watch`) and the web search's thread (`conduct::search`), which tell through a `Teller`. The plans' hook that stops a call's program stays the app's, handed to the watchdog (`Watch::on_call`) | done: `sid-harness` a1aa9b4, app d25c25d (1.53.5) |
| H2.4.3 | The run's input: `conduct::options` (`RunOptions` with `Models`, and the platform's `Clients`) in place of `options.rs`, which keeps reading the app's settings and implements `Clients` (`ProviderClients`). A scheduled run's gate is the job's | done: `sid-harness` 4a6e68c, app be440f0 (1.53.6) |
| H2.4.4 | The conductor (`conduct`, `conduct/*`) and the question loop (`conduct::execution`), on `RunHost`, `RunBrowser` and `RunTools` (`conduct::host`, with `Job` and `Lines`). `TabBrowser` implements `RunBrowser` (`browser/run_port.rs`), the window `RunHost` (`host.rs`). The vault's `keepable` and `is_yes_no` moved in too (memory-vault re-exports them). The tool catalog and `ask_picked` stay the app's until H2.5 | done: `sid-harness` d531894, app bd2ad23 (1.53.9) |
| H2.5.1 | The run's tools (`conduct::toolbox`): the platform's own (the clock, the page's site, the person's browser data) and the connected apps' tool definitions, with their read and write rules, argument checks, refusals and answers. The platform answers through `ToolHost`: the page's address, a request made through the page, the person's browser data and a connected app's call. The app keeps reading its store into the list of connected apps, and answering those four asks (Chromium, the profile, the Google and MCP services) | done: `sid-harness` a52b254, app 243bc3a (1.53.10) |
| H2.5.2 | The scheduled run's site rule and gate stay in browser-core, the shared Rust core the phones reach through mobile-bridge, so nothing of them is written twice. The harness asks them through `RunHost::on_sites` and the platform's `RunBrowser` | decided: no move |
| H2.6 | The harness test (route, intake, browse and answer with a scripted model and a fake page), and the runs measured before and after | done: `sid-harness` bbba99e (`conduct::end_to_end`: a conversation, a request for the web, a stopped run); the measure before is below, the measure after waits for runs on 1.53.10 or later |

The measure before H2, from `python3 packaging/agent_runs.py --since 20261212` (the runs of 12-12 to 12-14 02:45, all made
before the conductor moved):

- 10 legs: 5 runs answered, 6 stopped; 6 legs (60%) recorded no end of their own.
- The driving model (claude-haiku-5-5): 155 calls, median 9.4 s, p90 15.2 s; 79% of a run's wall time is spent waiting on
  it. Input per step: median 53k tokens, p90 131k; the prompt cache served 38% of the input and wrote 39%. 34 of the 155
  calls had a history over its budget.
- Looks with no picture: 0 of 170. Decision-model checks: 249, median 0.4 s.

The measure after is the same command on the runs of 1.53.10 or later: `python3 packaging/agent_runs.py --since
20261214-0800` (a run's folder is named by its local time, so a moment parts the runs of one day by a build). H2 moved code
and did not mean to change what a run does: the numbers should hold, and a change in them is a finding.

**H3 One page script and the page port (L).**

- `page.js` moves into the harness.
- `ports::Page` is written, with the harness's `observe` and `act` over it, from today's `TabBrowser`.
- The desktop implements `Page` on CEF (CDP).
- The harness's test browser runs the real script.

*Done when:* the harness's Chromium tests pass with the real script, the desktop's `browser/` is the CEF `Page` and nothing else, and the map-only looks and the step times are unchanged.

H3 is done in steps, each leaving the app working:

| Step | What | State |
|---|---|---|
| H3.1 | One page script: `page.js` and its tests move into the harness (`see/page.js`, `sid_harness::page::SCRIPT`), and the CEF engine runs the harness's copy. Its snapshot was already the harness's `Observation` | done: `sid-harness` 2f417df, app 552cb69 (1.53.11) |
| H3.2 | The `Page` port (§3.3) in the harness (`browse::Page`), with the site tool's page script (`site_call.js`, `toolbox::SITE_CALL`). The desktop implements it on CEF (`browser/cef_page.rs`), and `TabBrowser` asks its tab only through it; the CDP shapes (frame tree, world, a script's value, a file control's handle) stay in the implementation | done: `sid-harness` 81bdde5, app 2f03188 (1.57.1) and 862c039 (1.58.1) |
| H3.3 | The look in the harness over `Page` (`browse::Look`): the start page, the wait for a navigation's document, the map, the picture brought to the viewport's size, the survey, the browser's buttons, the time notes, the run's tabs and the twenty-second wait for a readable page; the run's stop and a scheduled run's hold (`browse::Pace`); which pages the run works on (`browse::web_address`). `TabBrowser` holds a `Look` and adds what only the app has (the pages read out of sight, the vault's secrets taken out); its actions use the look through `Look`'s methods until H3.4 | done: `sid-harness` a05b25e, app 643557b (1.58.2) |
| H3.4 | The run's browser in the harness (`browse::Tab`), in three steps. H3.4.1: the paste's Markdown writer and a chord's modifier names (`browse::markdown`, `browse::modifiers`). H3.4.2: what a run is handed of the vault and its secrets kept apart (`handed::RunVault`, `secrets::Secrets`, from memory-vault, which re-exports them). H3.4.3: `Tab` is the run's `Browser` and `RunBrowser` over `Page`: the act loop (Read only, held layout, fresh looks), the actions, the pages read out of sight, the vault's uploads and typing, the session scripts. A scheduled run's gate is the app's through `browse::Judge` (browser-core's policy and the owner's answer stay in the app), and real input goes through one seam: a platform with none gives the step to the person. The desktop's `browser/` is the CEF `Page`, the gate and `tab_browser` | done: `sid-harness` 6e6b124, ca18b2b, fb28a9a; app bc0fa47 (1.58.3), 5bb07e1 (1.58.4), 4cb765c (1.58.5) |
| H3.5 | The harness's test browser is a `Page` on Playwright (`tests/chromium.rs`): the DevTools calls the desktop makes on CEF, with the real `page.js` in an isolated world; its helper only relays them, presses keys, opens the out-of-sight pages and serves the test pages over HTTP (a run reads web pages only), and its own page reader is gone. The Chromium tests run `browse::Tab` and pass (four now: a price, a link, a form, two pages read out of sight). The runs are not measured yet: none was made since 02:45 on 12-14, before H2, so the measure after H2 and H3 is `python3 packaging/agent_runs.py --since 20261214-0800` once the owner has used 1.58.5 or later | done: `sid-harness` aa510af |

Left from H3.4 for H4: on a platform without real input the step goes to the person (`Tab`'s input seam); working the page by script events instead (a click, typing, a key through the page script) comes with the phone's `Page`, where it can be tried on WKWebView. Done in H4.4.

Left from H3.3 for H4: the look's words still name the engine ("Chromium could not open the page", "Waiting for Chromium to commit the navigation" and two more). They are the keys of the app's translations, so they stay until the phone's words are written, when they become the browser's and the catalogs follow. Done in H4.4.

**H4 The phones (L, iOS first).**

- mobile-bridge exposes `MissionHost`.
- iOS implements `Page` on WKWebView, and `Host`.
- The simple Sid and the full agent screens draw snapshots in place of the demo data. The generated types replace the hand-kept shapes of `AgentModel.swift`.
- Android is not planned yet: the phones are iOS only for now (the owner, 12-14). The bridge is shared Rust, so Kotlin can come later from the same types.

*Done when:* one scripted mission runs in the iOS app's unit tests (a scripted model and a local page), and the owner runs a real mission on an iPhone by hand.

H4 is done in steps, each leaving the apps working:

| Step | What | State |
|---|---|---|
| H4.1 | The runs of a platform's missions in the harness (`mission::Runs`): the person's intent carried out (the run told, a run begun or stopped, as the desktop's window does), each run on a thread of its own over the platform's ports (`runs::Platform`: the job, the run's host), and what the run says recorded as its mission's changes. A key's model clients (`conduct::KeyClients`: OpenRouter, or OpenAI and a server of its kind), which the phones use; the desktop's key path can use them later. Tested on the scripted platform: a request begins a run that answers, a stop ends one at once | done: `sid-harness` ea64993 |
| H4.2 | mobile-bridge exposes the missions to the iPhone app: the shapes the screens draw (one projection of `MissionSnapshot`, in Rust), the intents, `MobileAgent` over `Runs`, and the page port in FFI shapes (`MobilePage`: the page script's call as a function body, JSON as text, pictures as bytes), wrapped as the harness's `Page`. The words of an answer and the vault that keeps nothing moved into the harness first (`answers`, `mission::Unkept`), so a phone with no vault answers as a window with none. Tested on the Mac with a web view made of scripts (a mission with no key ends saying so and the app hears each change in order, the web view is asked as the harness asks a page, a mission is drawn); a scripted model's mission is the harness's test (H4.1). `prepare.sh` builds the library for the app's oldest iOS, and the app compiles with the bindings (Simulator, arm64) | done: `sid-harness` e82a508; app 8197acc (1.58.6), 01049f4 (1.59.0) |
| H4.3 | iOS: `MobilePage` on WKWebView. The harness's page script runs in a content world of its own (`callAsyncJavaScript`), the picture is `takeSnapshot` as a JPEG, loads and history are the web view's, and pages read out of sight get web views of their own. Every call hops to the main thread and waits; the harness never calls on the main thread Built as `AgentPage` (`SID/Web/AgentPage.swift`): the run works in the tab the app sets, else the one in front; a tab with no page is the start page; loads go through the store (HTTPS first, the blocker); `PageController` counts committed documents (a reload is a new one) and keeps why its last load failed; the picture is the viewport less the app's bars at one pixel a point; cookie names come from the tab's store. The app builds for the Simulator; nothing uses it until H4.5 | done: app 0884a4b (1.59.1) |
| H4.4 | Input with no real input: page-script operations that click, type and press keys by script events, used where the port has no real input; what they cannot do (a drag, a file picker) goes to the person (`Tab`'s seam). The look's words lose the engine's name, and the translations follow Built as `see/page_input.js` beside `page.js` (one `page::SCRIPT`): pointer and mouse events with the focus a press moves, the click of a press let go, text through the field's own value setter, Enter that sends a form, Tab, Backspace; a drag let go is no click. Tested on a hand-made document (`node --test`) and in real Chromium (the order form filled and sent with no real input) | done: `sid-harness` dc4328d; app 8db05af (1.59.2) |
| H4.5.1 | Simple Sid on the agent: with a model key, what the person asks in a tab is a mission of its own on that tab's page (`AgentHub` over `MobileAgent`, on `AgentPage`), and the mission is the conversation: the person's words, Sid's answers with their sources, the questions with buttons (options, Allow or Don't allow, Yes or No, Done on the page, Skip), typed text answering a detail question, the line of what the run does and Stop. Without a key Sid answers from the page as before. Settings gain an Agent page (provider, key in the Keychain, models; blank driving model = `default_agent_model`) | done: app dab21a0 (1.60.0) |
| H4.5.2 | The full agent home draws the missions: the composer starts a mission, the missions pane and the Sid pane draw `MobileMission` (state, steps from the plan, the question cards, the answer), and approve, choose, stop and continue send intents; the design demo's review screens keep their sample data Built as `AgentLiveView` and a live mode of `AgentState` (`UI/Agent/AgentLive.swift`): `AgMission(live:)` maps a mission onto the design's cards (running with its steps, waiting: slide to allow, choose, answer in chat, carry on after the page; failed with Try again; done with its answer; stopped), the composer answers a question waiting on words or starts a mission on the tab in front, and kept missions come back from the app's folder (the bridge's `kept`). Pause and the demo's remote and schedule ideas stay out of the live home | done: app d780db8 (1.61.0), 9066c6b (1.61.1: the design-only buttons hidden on live cards) |
| H4.6 | One scripted mission in the iOS unit tests (a scripted model and a local page); the owner runs a real mission on an iPhone by hand. Writing the test turned up two gaps, fixed first: with a model server of the person's own, the router and the checks of the screen still went to OpenRouter's or OpenAI's Decisions API with the page's state and pictures (desktop and phones), and the phones' answers had no sources. Now a server takes every call (`sid_harness::spoken::Spoken`, moved from the desktop's plan decider, asks its chat model in words; a blank decision model is the driving model; a server needs no key, `local`), and the missions' runner notes the pages the run looks at as the answer's sources (`mission::sources`; the desktop still keeps its own list from its window, `sidebar/sources.rs`, which can move onto this later). The bridge runs a whole mission on a local model server in Rust (`agent/own_server.rs`), and `SIDTests/AgentMissionTests` runs it in the app on a real WKWebView with `LocalModelServer` | test done: harness 87b7fae, app 5cc8f9d (1.61.2), fa1ee45 (1.61.3), passed on the iPhone 17 Simulator; the owner's iPhone run is next |

## 5. How this fits the Full Agent plan

- **Phase 0 (stabilize the loop)** is unchanged. Its harness parts now reach every platform.
- **Phase 1 (the mission core)** is built in the harness as H1 and H2: WP1.1, WP1.2 and WP1.5. WP1.3 (resume) and WP1.4 (several missions and the slots) live in `mission/host`.
- **Phase 2 (Ask protocol v2):**
  - The questions, their answers and how answers are routed are the harness's protocol (§3.2).
  - The cards are each platform's views of it. `full-agent-harness.md` §4.12 lists one set of cards for both desktop views, and each phone draws the same kinds.
- **Phase 3 (the workspace)** is views, made on each platform.
- **The lanes.** The harness lane grows, and a phone lane opens at H4.

## 6. How it is tested (no app control)

- **The harness:**
  - a scripted model, a fake page and a fake host for every route;
  - the view-parity test;
  - `reduce` tests with the edge cases: a repeated sequence number, an answer to a closed question, a finish while waiting;
  - the real page script under Chromium (`tests/browser`).
- **mobile-bridge:** Rust tests of `MissionHost` with fake ports. The apps' unit tests cover the port adapters and the generated types.
- **The desktop:** the unit tests, and the owner's checks by hand.
- **Every package:** runs measured before and after with `packaging/agent_runs.py`.

## 7. Risks

1. **Slower releases.** With most of the agent in the harness, a change to the agent waits for a harness release before it reaches `main`. A branch builds against the sibling checkout meanwhile (§8, decision 1), so only the merge waits.
2. **A harness that is no longer general.** The harness's README says the host supplies the browser and the model. Sid's settings, the data behind its tools and the plans' programs stay behind ports or in `browser-core`. Otherwise the harness becomes Sid's app crate under another name.
3. **Moves that change behavior.** Move code as it is, one package per series of commits, with the tests green at each commit, and measure the runs.
4. **Threads on iOS.** A port called on the main thread deadlocks, so the rule of §3.6 holds everywhere.
5. **What a phone can do.** Script-only input and short background time limit phone missions. Some missions stay on the desktop, or later run on the Mac and are followed from the phone.
6. **Two repositories.** A harness change and the app change that uses it land in that order: the harness first (released, or on the sibling path), then the app.

## 8. Decisions for the owner

All three were made on 2026-12-14.

1. **How the app picks up harness changes.** A branch builds against the sibling checkout while the harness change it needs is not published: a `sid-harness = { path = "../sid-harness" }` line in the root `Cargo.toml`'s `[patch.crates-io]`, as the harness's README suggests. `main` builds only the published release, pinned in `Cargo.lock`. AGENTS.md (Dependencies) has the steps. `packaging/harness_pin.py` checks `main`, and CI runs it on every pull request into `main`. The other choices were to publish a release for every agent change, or to bring the harness into the `sid` workspace.
2. **Which phone first.** iOS, then Android: the iPhone release is under way. On 12-14 the owner narrowed it: iOS only for now, no Kotlin yet.
3. **iOS without real input.** The iOS page port sends script events. A step that needs real input is handed to the person (§3.3).
