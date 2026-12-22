# Full Agent: a stable harness and an Aside-style workspace (plan)

(Written 2026-12-11 for the owner, from the code at `feat/skill-set` 1.27.2 (a55f36a), `sid-harness` 0.3.1 (7c40457) and the 59 run folders in `~/Library/Application Support/SID/runs` (12-07 to 12-11).)

**2026-12-14: where the mission core lives.** The owner widened this plan's principle to every platform. The desktop's panel and Full Agent, and the iPhone's simple Sid and full agent mode, are one agent, and `sid-harness` holds as much of it as it can (`docs/agent-core.md`). The mission core of this plan is therefore built in `sid-harness`, not in `crates/desktop/src/agent`:

- the mission model, the store and the RunHost (§4.1 to §4.4);
- the module layout of §4.12.

Where the two plans differ on where code lives, `agent-core.md` wins. The rest of this plan (the loop's speed, the workspace, the cards) stands.

**2026-12-15: the workspace, next.** The owner asked again for the Today rail, the previews and the question cards, and for the profile in the top bar. §11 holds what Aside does today, what Sid has, and where each piece is built on the harness-first core.

**The work packages, their order, the targets and the checks are built and gone from this page** (sections 5, 6 and 8, 11.4, 12.5 and 13.3, and both appendices). Its git history has them; the other sections keep their numbers.

## 0. In one page

**The principle (the owner's, 2026-12-11).** Full Agent and the agent panel are **one agent with two views**. In both, the engine, harness, behavior, actions, tools, questions, permissions, memory, thread and missions are the same; only the UI differs. Today that holds only at the bottom. Both views start the same `Run` (`Run::start` → `conduct` → `sid-harness`), but everything above it is written twice, and the two copies have drifted (C5). Every part of this plan serves this rule. §3.0 lists what the two views may and may not do differently.

**The problem.** Full Agent is slow, a third of its runs end with no end recorded (stopped, closed, lost or crashed, with no way to take them up again), it works half-blind whenever its page is not on screen, and its window is a demo shell around one chat stream: the Today panel exists only with `SID_DEMO=1`, every question is a row of chips in the chat, and one mission runs at a time.

**The plan has three parts.**

1. **Stabilize the loop.** Make each step fast and cheap (model transport, context budget, skills), give the agent its screenshots back on parked pages, remove the crash paths, and measure every run.
2. **One mission core.** A `Mission` that lives outside the window. It is event-sourced, saved and resumable, and one `RunHost` runs it for every kind of run: Full Agent, the panel's chats, scheduled tasks and background runs. Full Agent and the panel become two views of the same missions. A typed **Ask protocol v2** turns every question the agent asks into a card with recommended options, an "Other" field to type in, and a clear answer path.
3. **The workspace.** Three panes:
   - **Left, Today:** Needs you, Running, Upcoming, Reminders and Routines.
   - **Center, Mission:** the transcript and a composer that steers or queues.
   - **Right, Context:** live previews of the agent's tabs, with the question cards on top whenever the agent needs the person.

The order matters: the workspace is worth little on a loop that takes 7 to 14 seconds a step and dies with its window.

## 1. What the owner asked for

> "it should show reminders, routines, upcoming on left side, preview of tabs or option choosing while working like recommendation cards & other (typing available)... for every question that AI ask during work on the right side" and "make full plan of this stable harness architecture".

The reference is Aside. Its docs were read on 2026-12-11 (`docs.aside.com/help/tasks.md`, `/help/automation.md`), and the teardown's `repo-features.json` has the rest. What matters here:

- Tasks run in parallel in background **Agent Tabs** without taking over the window. **Agent Activity** shows live tab previews with the agent's cursor, and hovering a task previews its active tab.
- When a task needs the person it posts an **interactive card**. The kinds are: question and approval; screen handoff (take control of the live preview and hand it back); secure form; vault unlock and approval (Once, This task, Always); and draft preview. Question cards allow several choices and free input.
- **Messages while Aside works** are either queued for after the task (the default) or sent right away to steer the current step.
- **Routines** run on an interval, daily, on weekdays, weekly or on a custom rule, or one time ("Remind me on Friday at 3 PM…"). They show **Needs attention** when a run waits for an approval. They keep a run history, skip missed runs (at most one catch-up), and notify on the first failure in a streak.

## 2. What is wrong today

### 2.1 Numbers

They come from the runs folder, read on 2026-12-11. `python3 packaging/agent_runs.py` prints them again.

| Measure | Value |
|---|---|
| Run legs (one harness run on pages or apps) | 54, plus 5 run folders that never reached a leg |
| Legs that ended with no end recorded by the harness (stopped, window closed, connection lost or crash) | **18 of 54 (33%)**; 13 of 34 since 12-08 |
| Driving-model call on the Claude plan (`claude -p` started for each call), `claude-haiku-5-5`, effort `medium` | **median 6.8 s, p90 14.3 s** (814 calls) |
| Driving-model call through a key (OpenRouter) | `gpt-6-luna` median 3.2 s (83 calls); `anthropic/claude-haiku-5.5` median 2.7 s (5 calls) |
| Wall time spent waiting on the driving model | 55% over all legs; **516 of 530 s** in the last long run |
| Input tokens per step | median 37k, p90 60k |
| Prompt tokens served from the cache, per step (the two long runs) | **only the system prompt** (22.2–22.5k), at every step; the history (30–75k) never |
| History against its budget, last long run | 50–80k against a 40k budget from step 6 on |
| Prompt cache: read and written, as a share of input tokens | 34% read, **41% written** |
| Skills offered to every run since 12-10 | 23 |
| Looks with no screenshot (noted "Chromium could only provide the page map" in the step's own `N.json`; see C4) | **11 of 11** in a run at 13:38 on 12-11, 9 of 27 in the long run before it; 24 of 1159 looks in all |
| Decision-model checks (Jev) | median 0.54 s (648 calls); not a problem |

### 2.2 Causes, worst first

**C1. Every step is slow.** On the Claude plan each model call starts `claude -p … --no-session-persistence` (`crates/desktop/src/agent_settings/subscription/claude.rs`). That costs a program start and a sign-in read, then a `medium`-effort answer from a prompt of about 40k tokens. Every plan call of every run shares four program slots (`process.rs`, `MAX_RUNNING = 4`), whatever the call is for: driving, planning, summaries, and the checks too when no key is kept beside the plan (`options.rs` `decider()`). A step takes 7 to 14 seconds before any action, and a 30-step task takes several minutes.

**C2. On the plan, the history is never cached.** The harness keeps its history append-only and marks where a provider may cache it: `Message::cache` on the end of the history and one turn back (`engine/run/model_step.rs`). The plan transport throws the marks away. It flattens every message after the system prompt into one user message (`agent_settings/subscription/prompt.rs` `flatten`), so the only stable block the program can cache is the system prompt.

In both long runs the cached tokens stay at the size of the system prompt (22.2–22.5k) at every step, with or without a fold. The 30 to 75k tokens of history and look are sent fresh each time, and the cache is written (41% of input) more than it is read (34%).

In the last long run the history also stayed above its budget from step 6 on: 50 to 80k against the 40k that `history_budget()` (`sidebar/agent/conduct/history.rs`) gives Claude. The turns kept whole after a fold (`keep_turns` 8) are larger than the budget, so a fold cannot bring it under.

On top of that, 23 skills ride along on every run. (An earlier version of this plan read `foldsTotal` in `state.json` as folds per step; it counts the turns folded.)

**C3. A run dies with its window and cannot be taken up again.** The mission is `BrowserWindow::full_run: Option<Run>` (`window.rs`), and the panel's runs live in the sidebar. A closed window, a quit, a lost channel or a crash ends the run. The harness writes `state.json` (format version 1) at every step, but nothing reads it back. Such runs are part of the 33% above. The rest are the person's Stops: the harness sets `finished` only when a run reaches its own end (`engine/run/finish.rs`, `reply.rs`), so the folder cannot tell a Stop from a quit or a crash, and that is a gap of its own.

**C4. The agent is blind when its page is not on screen.** `Run::dispatch` (`sidebar/agent.rs`) refuses `PageRequest::Screenshot` when the page is not `visible`, and `poll_full_agent` (`window/agent.rs`) computes `visible = !self.full_agent && front`. While the Full Agent view covers the window, or the person is on another tab, every look is map-only ("Chromium could only provide the page map for this look"), although the run is in `hybrid` mode. Yet the parked page is still laid out and painted (`engine-cef/src/runtime/pages.rs` `prepare_background`, plus the anti-throttling switches in `runtime/startup.rs`). The refusal came with the live agent on 12-03 (ebc1363), before parking existed, so it is probably no longer needed.

**C5. Two agents where there should be one.** Full Agent and the panel share the bottom: `Run::start` in `sidebar/submit.rs` and in `window/agent.rs` starts the same thread, `conduct` and harness. Above that they split:

| Layer | Panel | Full Agent |
|---|---|---|
| Thread (what the next run is told) | `sidebar.chat`, one per tab's chat | `full_chat`, its own (`window.rs`) |
| Where a run starts | The current tab, plus the tabs given as reference (`tab_context`) | A blank tab (`window/agent.rs`) |
| Event translation | `poll_chat_run` (`sidebar/events.rs`) | `poll_full_agent` (`window/agent.rs`) |
| Questions | Its own cards: a detail card with its own field, approval buttons, offers, yes or no (`sidebar/ask.rs`, `ask/cards.rs`) | Chips in the chat (`agent-home/src/home/live/questions.rs`) |
| Keeping an answer in the vault | `sidebar/ask.rs` | `keep_full_answer` (`window/agent.rs`) |
| Typed text while a question is open | Answers the first question, or says "Use the approval buttons" (`sidebar/submit.rs`) | Answers the first question, or says "Choose Allow…" (`submit_live`) |
| Status of a slow call, plan, drafts | Shows `Status` and every `Draft`; drops `Plan` | Drops `Status` and most of `Draft`; shows `Plan` |
| Runs at once | One per chat; the others are parked | One |

The two views also lock each other out. While a Full Agent mission runs, the panel answers every message with "Open Full Agent to reply to or stop its active mission." (`sidebar/submit.rs`), and it starts no waiting task.

Scheduled and background runs add two more pumps (`window/scheduled/poll.rs`, `window/runs/background.rs`). In all, the same `Event` is translated by hand in four places, and a fix in one reaches none of the others. `poll_full_agent` ends in `_ => unreachable!(…)`, which aborts the whole browser if `dispatch` ever returns an event it does not list.

**Update 2026-12-14 (1.48.0).** The runs of 12-13 showed the cost of the split: `full_chat` was never reset, so a mission the person had stopped became the plan of the next one (its words were the next mission's milestones). The Full Agent no longer has a run, a thread or a pump of its own. A mission is the chat of a tab of its own, begun by the panel's `begin_run`. The panel's pump (`poll_chat_run`) hears it and shows each event in the Full Agent too (`sidebar/full_view.rs`). Its answers, Stop and messages go through the panel's own functions. `full_run`, `full_chat` and `poll_full_agent` are gone, and so is the lock-out. Still left of C5: the question surfaces (chips and cards), the typed-text rule of each composer, a Full Agent that shows only its own mission, and the scheduled and background pumps.

**C6. One question surface for six kinds of question.** `live_question` (`agent-home/src/home/live/questions.rs`) turns every question into a chat card with chips, whether it is a reply, a permission, a tool permission, a private detail, a vault detail or a yes/no. Typed text goes to "the first open question" (`submit_live`), so while a question is open the person cannot message the run without answering it. A card has no recommended answer, no reason and no preview, and allows only one choice. A question the run goes on without looks the same as one it waits for. The harness's `Question` and the model's `Asking` (`sid-harness/src/engine/run/question.rs`, `llm/model.rs`) carry only plain option strings.

**C7. The workspace is a demo shell.**

- The Today panel is drawn only in the demo (`home/view.rs`: `.when(home.showing_demo(), …)`).
- One mission at a time: `LiveRequest::Start` returns early when `full_run` is set.
- There are no previews: `capture_tab_preview` returns early under Full Agent, and it only ever captures the active tab.
- `request_animation_frame()` runs on every render, so the view redraws at the display's rate even when idle.

**C8. The harness has no green baseline.** `cargo test --lib` in `sid-harness` has 17 long-standing failures, so a new failure cannot be told from an old one.

## 3. Target: what the person sees

### 3.0 One agent, two views

The panel and Full Agent show the same missions:

- A mission started in the panel is listed in Full Agent.
- A mission started in Full Agent is the chat in its tab's panel.
- Either view can answer the mission's questions, steer it or stop it.
- **Open in Full Agent** and **Show beside its page** switch between the views without touching the run.

| The views may differ in | The views may never differ in |
|---|---|
| Layout and density: the panel is one column beside the page; Full Agent has three panes | The mission, its state, its thread and its history |
| Where the cards sit: inline under the panel's chat, or in Full Agent's right pane. Both draw the same card components (§4.12) | The questions: their kinds, options, recommendation and Other, and how an answer is routed and kept |
| Previews: only Full Agent shows them, since the panel sits next to the page | The engine, the harness, the models and their settings, the tools, the skills and the vault |
| Default context: the panel attaches its tab as a removable chip, as Aside's side panel does. Full Agent attaches nothing and starts on a blank tab. Both take `@` to attach tabs | Permissions and grants; Stop, Steer and Queue; the watchdog; resume |
| The Today rail exists only in Full Agent | Notifications and Needs you |

The default context is an input the person can see and change, not a branch in the code. A test holds the rule: the same scripted mission, driven through the intents of either view, must give the same commands (§7).

### 3.1 Layout (wide window, 1200 pt and up)

```
┌──────────────────────────────────────────────────────────────────────────────────────┐
│ ◉ Sid · Working on "Book the dentist"   [Missions ▾ 2 running · 1 needs you]  Browser │
├───────────────────┬──────────────────────────────────────────┬───────────────────────┤
│ TODAY             │ Book the dentist                ● Working │ CONTEXT               │
│                   │ ☑ Find open slots  ☐ Pick one  ☐ Confirm  │ ┌───────────────────┐ │
│ NEEDS YOU (1)     │                                           │ │ ★ Needs your pick │ │
│ ▸ Flight: pick a  │ You  Book a cleaning next week, mornings  │ │ Which slot?       │ │
│   fare            │ Sid  Opened clinic site · read 2 pages ▸  │ │ ┌★ Tue 9:30 ─────┐│ │
│                   │ Sid  Found 3 morning slots next week      │ │ │ First morning,  ││ │
│ RUNNING (2)       │ ┌ Asked · Which slot? ─ waiting ────────┐ │ │ │ no conflict    ││ │
│ ▸ Book dentist  ● │ └───────────────────────────────────────┘ │ │ └────────────────┘│ │
│ ▸ Flight to Jeju ●│                                           │ │ ┌ Thu 10:00 ─────┐│ │
│                   │                                           │ │ └────────────────┘│ │
│ UPCOMING          │                                           │ │ ┌ Other… ________┐│ │
│ 10:30 Standup  📅 │                                           │ │ └────────────────┘│ │
│ 14:00 Weekly news │                                           │ │ [Let Sid decide]  │ │
│       digest  ↻   │                                           │ │        [Confirm ⏎]│ │
│ 17:00 Call mom ⏰ │                                           │ └───────────────────┘ │
│                   │                                           │ AGENT TABS (2)        │
│ REMINDERS     ＋  │                                           │ ┌──────────┐┌───────┐ │
│ ○ Renew passport  │                                           │ │clinic.kr ││maps   │ │
│   Fri 15:00       │                                           │ │ ⌖ typing ││       │ │
│                   │ ┌───────────────────────────────────────┐ │ └──────────┘└───────┘ │
│ ROUTINES          │ │ Message Sid…            [Steer ▾] ⏎  ■ │ │ Take over · Open tab  │
│ ↻ News digest 14h │ └───────────────────────────────────────┘ │                       │
│ ⟲ Expense report  │                                           │                       │
└───────────────────┴──────────────────────────────────────────┴───────────────────────┘
```

Widths: left 260 to 300 pt, right 340 to 420 pt, center takes the rest. Sid's avatar and state move into the top bar (small). The neural canvas becomes an optional backdrop that does not redraw while nothing moves.

### 3.2 Left rail: Today

| Section | What it lists | Source | Actions |
|---|---|---|---|
| **Needs you** | Every open blocking question, handoff and approval, across missions and scheduled runs, oldest first | Mission store (asks in state `Waiting` or `Handoff`) | Click opens the mission and brings its card up on the right |
| **Running** | Active missions with one status line, from the last step message, and elapsed time | Mission store | Open, Stop; drag to reorder priority (later) |
| **Upcoming** | A timeline of the next 48 h: calendar events, scheduled tasks' next runs, reminders | Agenda service (§4.6): Google Calendar (when connected), `schedule::due`, reminders | Event: **Prepare** (start a mission with the event as context). Task: **Run now**, Pause. Reminder: Done, Snooze |
| **Reminders** | Open reminders with due time; ＋ adds one inline ("Fri 3 pm renew passport") | `Schedule` of kind Reminder (§4.6) | Done, Snooze, Edit, Turn into a mission |
| **Routines** | Scheduled tasks (↻ next run, last result: ok, failed or needs you) and recorded routines (⟲ replay) | `preferences.agent.schedules`, `preferences.agent.routines` | Run now, Pause or Resume, Run history, Replay |
| **Interrupted** (only when any) | Missions cut off by a quit, a crash or a closed window | Mission store | **Resume**, Discard |

Empty states teach. With nothing upcoming and no calendar connected, the rail says "Connect Google Calendar to see what's next" with a link to `sid://settings/services`. Badges: the count of Needs you goes on the Full Agent toolbar button and in the Dock (macOS).

### 3.3 Center: the mission

- **Switcher** at the top: running missions, Needs you and Done today. Each mission keeps its own transcript and tab group.
- **Transcript:**
  - the person's messages and Sid's;
  - step groups, folded to one line ("Opened 3 pages · read 2 · typed in 1 field ▸");
  - the milestones checklist, pinned (from `Event::Plan`);
  - a compact record of each question and its answer ("Asked: Which slot? → Tue 9:30");
  - the result card: the answer, its sources (`Run::visited`, the quotes) and its files.
- **Composer**, always typable:
  - While a mission works, Enter **steers** it (today's behavior: `Command::Message` reaches `Agent::say` at once). **Queue** (a menu next to Send) holds the message for when the run ends, then sends it as the next turn of the same thread. Stop (■) is always there.
  - When a question is open, the composer never answers it by itself. A chip says "Answer on the right, or send as a message". The card has its own "Other" field.

### 3.4 Right pane: Context

What the pane shows depends on the mission's state:

| Mission state | The right pane shows |
|---|---|
| Working | **Agent Tabs**: thumbnails of the mission's tabs. The tab the agent acts on is enlarged, with the agent's cursor and the last action ("Typing in Email"). Below them: the resources used (vault notes, skills, tools), from `Event::Resources`. |
| Waiting (question) | The **card stack** on top: one card at a time, "1 of 3" when more wait. Under it, the preview of the tab the question is about, so the person can judge the options. |
| Handoff (sign-in, CAPTCHA, a detail typed on the page) | A large live preview with **Take over**. That switches to Browser on the mission's tab and the run waits. A **Give back** chip in the browser toolbar returns to Full Agent and resumes (today's "Continue"). |
| Done | Result, sources, downloads, and the answers offered to keep (Save or Skip). |
| Idle | Today's finished missions, and the suggestions that come from Upcoming ("Prepare for 10:30 standup?"). |

### 3.5 The cards (Ask kinds)

Every card has a title (what is asked), an optional one-line **why**, its options and its answer controls. Keys: 1 to 4 pick an option, Enter confirms (the recommended option when none is picked), Tab goes to Other, Esc dismisses a card that does not block.

| Kind | When | What the card shows | Blocks the run? | Comes from today's |
|---|---|---|---|---|
| **Choice** | The agent must pick among options it found | 2 to 4 option cards: label, detail, ★ at most one **Recommended** with its reason, an optional preview (a crop of the page region or a tab thumbnail). Then "Other…" with an inline field, and "Let Sid decide" | Yes, or no with a default (see Assumption) | `LiveQuestionKind::Reply` with options |
| **Multi-choice** | Several can apply ("which of these to compare") | Checkboxes, Other…, Confirm | Yes | (new) |
| **Text** | An open detail ("Which name on the booking?") | A field, suggestions as chips, Skip | Yes | `Reply` without options |
| **Detail** | A detail of the person's that a form needs (`Question::about`) | A field or page options, *Keep private* toggle, *Save to vault* (on), Skip | Before leaving the page | `Detail` |
| **Secret** | An identity, licence or account number | A masked field. Kept as a private vault note, and the model never reads it | Yes | `Private`, `Detail{private}` |
| **Approval** | An irreversible step (send, pay, post, delete, create an account, attest) or a connected-tool write | What will happen, where, and a summary of the arguments (no secrets). **Allow once**, **Allow for this task**, **Always on this site** (only the kinds that are kept today), **Don't allow** | Yes | `Permission`, `ToolPermission`, the tool grant offer |
| **Yes/No** | A fact about the person the run stopped on | Yes, No, "Remember" | Yes | `Fact` |
| **Handoff** | The person must act on the page | Large preview, Take over, Continue | Yes | `Paused`, the handoff "Continue" |
| **Assumption** | The run went on with a choice it made (`Reply::assumed`) | "I picked Tue 9:30 because it is the first morning slot. **Change**" | No | (new: today only in the trace) |
| **Keep** | Answers the run typed that the vault lacks | Title and text, Save or Skip | No | `Proposals` |

Option limits: label at most 60 characters, detail at most 140, at most 4 options plus Other. The harness checks these (§4.5) so that a bad reply can never draw an empty or overflowing card.

### 3.6 Narrower windows

- **960 to 1200 pt:** the left rail narrows to icons with badges (Needs you, Running, Upcoming). The right pane stays.
- **Under 960 pt:** today's compact segmented control stays (`home/view.rs` `Pane`), with Today, Mission and Context. A new question raises a bottom sheet with the card. The Needs-you badge goes on the segment.

### 3.7 Aside parity

| Aside | Sid after this plan | Different on purpose |
|---|---|---|
| The side panel (Ask Aside) and the full-page New task composer create the same Tasks, listed in one sidebar | The panel and Full Agent are views of the same missions (§3.0) | — |
| Agent Tabs, live previews with cursor | Agent Tabs group (exists: `tabs.rs` `RunTabs`), right-pane previews (§4.7) | Previews reuse the run's own screenshots first: no extra capture cost |
| Interactive cards: question, approval, handoff, secure form, vault, draft | Ask kinds §3.5 | Secrets never reach the model (existing vault design) |
| Steer and queue (default: queue) | Steer and Queue (default: **Steer**; see §10) | Sid's run already takes messages mid-step |
| Routines (cron, one-time, Needs attention, run history) | Scheduled tasks plus reminders, Needs you, run history (exists in `window/scheduled`) | Recorded routines (replay) are Sid's own |
| Notifications: needs attention, done | Same (exists: `app/notifications`) | — |
| Parallel tasks | Several missions (slots, §4.4) | Budget is per profile, person-facing first |

## 4. Target architecture

### 4.1 Layers

(Since 2026-12-14 the supervisor, the store, the ask broker and the translation of run events live in `sid-harness`, and each platform keeps only its views and its page and host ports: `docs/agent-core.md` §3.1. The rules below hold as they are.)

```
 agent-home (GPUI views, no desktop deps)          desktop (window, services)
┌──────────────────────────────────────┐   ┌────────────────────────────────────────────┐
│ AgentWorkspace                        │   │ MissionSupervisor (one per profile, global)│
│  Today rail · Mission · Context pane  │◀──│  MissionStore: events.jsonl + snapshot     │
│  renders MissionSnapshot / Agenda     │   │  AskBroker · Agenda · Notifier · Slots     │
│  emits UserIntent ───────────────────┼──▶│  reduce(RunEvent | UserIntent) → snapshot   │
└──────────────────────────────────────┘   └───────────────▲──────────────┬─────────────┘
                                                            │ RunEvent     │ RunCommand
                                            ┌───────────────┴──────────────▼─────────────┐
                                            │ RunHost (per window: owns the engine side)  │
                                            │  one pump · translate(Event) → RunEvent     │
                                            │  Run::dispatch (page requests) · Watchdog   │
                                            └───────────────▲──────────────┬─────────────┘
                                                  thread    │ Event        │ Command
                                            ┌───────────────┴──────────────▼─────────────┐
                                            │ run thread: conduct → sid-harness Agent     │
                                            │  ports: TabBrowser · ToolPort · Model       │
                                            └───────────────▲──────────────┬─────────────┘
                                                            │ PageReply    │ PageRequest
                                            ┌───────────────┴──────────────▼─────────────┐
                                            │ engine-cef: pages, parking, capture, CDP    │
                                            └────────────────────────────────────────────┘
```

The rules that make it stable:

1. **One agent, two views.** Nothing below the views branches on which view started a mission or shows it (§3.0). The views send the same `UserIntent`s and render the same snapshots.
2. **One owner of mission state.** The supervisor owns it, and views only render snapshots. A window hosts a mission's tabs but does not own the mission.
3. **One translation of run events,** in the RunHost. Each consumer (Full Agent, the panel, the Runs panel, Settings > Scheduled) renders the same snapshot its own way.
4. **Everything is numbered and saved.** Each `RunEvent` has a sequence number, the store appends it before it is shown, and a restart rebuilds the snapshot from the log.
5. **No panics on the event path.** An unknown event is logged and ignored. A panic in the run thread becomes `Finished(Err)` with a crash note in the run folder.
6. **Questions are data, not chat rows.** An ask has an id, a kind and a state. Answers are matched by id and never by "the first open one".

### 4.2 Mission model and lifecycle

```rust
// crates/desktop/src/agent/mission/model.rs (new)
pub(crate) struct Mission {
    pub id: MissionId,            // "m-20261211-122122-161f"
    pub title: String,            // first line of the goal, ≤ 100 chars
    pub goal: String,
    pub trigger: Trigger,         // Person | Schedule(id) | Reminder(id) | Background
    pub started_in: View,         // Panel | FullAgent: shown in lists, never branched on (§3.0)
    pub thread: Chat,             // the one thread both views add to (today: sidebar.chat and full_chat)
    pub context: Vec<Attachment>, // what the person attached: the panel's tab chip, @tabs
    pub state: MissionState,
    pub host: Option<WindowRef>,  // the window whose engine holds its tabs
    pub tabs: Vec<TabId>,         // the run's tab group (RunTabs)
    pub legs: Vec<LegRef>,        // runs/<folder>/<leg> for each harness run
    pub transcript: Vec<Entry>,   // person, Sid, step group, ask record, result
    pub asks: Vec<Ask>,           // open and closed, by id
    pub queued: Vec<String>,      // messages held for after the run
    pub plan: Option<Milestones>,
    pub metrics: Metrics,         // steps, model ms, act ms, tokens, cache read/write, folds, asks
    pub created: Moment, pub updated: Moment,
}

pub(crate) enum MissionState {
    Queued,                         // waiting for a slot
    Starting,                       // routing, intake, search
    Working { phase: StepPhase },   // Observing | Deciding | Acting | Checking
    Waiting { ask: AskId },         // a blocking ask is open
    Handoff { ask: AskId },         // the person acts on the page
    Stalled { phase: StepPhase, since: Moment }, // the watchdog's limit passed
    Done, Failed { why: String }, Stopped,
    Interrupted { at_step: u32 },   // the window closed, the app quit or crashed: resumable
}
```

```
Queued → Starting → Working ⇄ Waiting / Handoff
                      │  ⇅ Stalled (watchdog) → Working | Stopped
                      └→ Done | Failed | Stopped
any live state ──(window closed, quit, crash)──▶ Interrupted ──Resume──▶ Starting
```

### 4.3 Mission store: event log, snapshot and resume

- Layout: `<data>/missions/<id>/events.jsonl` (append-only), `snapshot.json` (written again on each state change, atomically: write a temporary file, then rename) and `<data>/missions/index.json`. The harness's `runs/<folder>` stays as it is; `Mission::legs` points at it.
- `fn reduce(mission: &mut Mission, event: &MissionEvent)` is pure and unit-tested. `MissionEvent` = `RunEvent` ∪ `UserIntent` ∪ `SupervisorEvent` (slot given, watchdog, interrupted).
- Flushing: an ask, an answer or a state change is flushed at once. Progress lines and frames are batched every 250 ms. Frames are not logged at all: only the last thumbnail per tab, in memory.
- Never stored: secret values (a Secret ask keeps its label and vault key only), page text from private or Tor windows, and preview frames from private windows.
- **Resume.** At launch, a mission left `Working`, `Waiting` or `Stalled` becomes `Interrupted { at_step }`. Resume does the following:
  1. A new `Agent::restore(state.json)` in `sid-harness` brings back the memory, the questions asked, the grants given and the milestones.
  2. The tab group is opened again at the last URL of each tab.
  3. The open asks come back as cards.
  4. The run goes on with a message in the manner of `Command::Continue`'s ("I'm ready for you to continue. Check the page as it is now.").

  A mission interrupted more than 24 h ago offers **Start over with the same goal** instead.

### 4.4 RunHost: one pump for every run

```rust
// crates/desktop/src/agent/host.rs (new)
pub(crate) enum RunEvent {                     // UI-agnostic, numbered by the host
    Phase(StepPhase),                          // heartbeat for the watchdog and the header
    Step { n: u32, message: String },          // Event::Progress / Action
    Note { text: String, detail: String },
    Plan(Milestones),
    Frame { tab: TabId, image: Arc<RenderImage>, cursor: Option<(f32, f32)> },
    Asked(Ask), AskClosed { id: AskId, by: ClosedBy },
    Assumed(Vec<String>),
    Handoff { ask: AskId, reason: String },    // Event::Paused
    Resumed,
    Resources(Vec<ResourceEvent>),
    Offer(Vec<Proposal>),                      // Event::Proposals
    Draft(DraftNote),
    Status(Option<String>),                    // slow model call, as today
    Picture(Picture),
    Finished(Outcome),                         // answer, sources, stop info, metrics
}
```

- `Run::dispatch` stays: it answers page, tab, session and research requests against the window's engine.
- `translate(Event) -> Option<RunEvent>` is written once (`agent/host/translate.rs`) and covers every variant, with a test that fails when a new `Event` variant is added without a mapping.
- The four pumps go, one at a time: Full Agent first, then the panel's chats, then scheduled, then background. Each step keeps today's behavior and tests, for example `sidebar/agent/tests.rs` `full_agent_streams_resource_events_and_waits_for_tool_approval`.
- **Views.**
  - The panel shows the mission of the tab in front; today `follow_active_chat` picks that tab's chat.
  - Full Agent shows the mission selected in its switcher.
  - Both start missions through the same `UserIntent::Start { goal, context }` (the panel's tab chip is one `Attachment`), and both answer, steer, queue and stop through the same intents.
  - The lock-out ("Open Full Agent to reply…" in `sidebar/submit.rs`) goes away.
- **Slots.** Today each window has `MAX_ACTIVE = 3` (`window/runs.rs`), shared by every run kind. That becomes a profile budget with priorities: person-facing missions first, then scheduled, then background. The plan transport's program slots (`MAX_RUNNING = 4`) get the same priority, so a mission's driving call never waits behind another run's summary.

### 4.5 Ask protocol v2 (harness ↔ app ↔ cards)

The model writes a question like this, in the reply schema (`llm/model/schema.rs`):

```json
"question": {
  "text": "Which slot should I book?",
  "why": "Three morning slots are open next week; Tuesday is the earliest.",
  "kind": "choice",                       // choice | multi | text | confirm
  "options": [
    {"label": "Tue 9:30", "detail": "First morning slot, no calendar conflict", "recommended": true, "node": 412},
    {"label": "Thu 10:00", "detail": "Same clinic, later in the week"}
  ],
  "blocking": true,                       // false: the run goes on with the recommended option
  "about": null, "private": false
}
```

- **Compatibility.** A sentence alone, or options as plain strings, still parse, as `Asking`'s `Deserialize` does today. Old replies become `kind: choice` with nothing recommended.
- **Harness checks** (new `act/ask/validate.rs`):
  - at most 4 options, labels and details clipped (§3.5);
  - at most one `recommended` for choice;
  - `node` must exist on the current map, or it is dropped;
  - `blocking: false` needs a recommended option or an `assumed` line;
  - `about` or `private` force the Detail or Secret kinds;
  - irreversible kinds are approvals the harness makes itself (never from the model's text).
  
  A question that fails the checks is sent back once, as `done` is today (`gate`).
- **Question v2** (`engine/run/question.rs`) adds `kind`, `why`, `options: Vec<Choice { id, label, detail, recommended, node }>`, `multi`, `blocking`, `default`, `asked_at_step`. `needs_decision()` and `waits()` keep their meaning.
- **Answer.** `AskAnswer { id, picked: Vec<ChoiceId>, other: Option<String>, scope: Once | Task | Always, remember: bool }` maps to today's commands: `Command::Answer`, `Private`, `Skip` and `Continue`, then `Agent::answer_decided`, `resolve_tool`, `answer_private` and `decline`. The answer reaches the model as today's message, plus the option's label and id so that the model can act on it.
- **Previews in options.** `node` gives the box on the page map. The host crops that box from the look's screenshot (in the run thread, before the event is sent) and attaches the crop to the option.
- **Ask early, once.** The intake already offers the tool grant at the start (`offer_tool_grant`). The same pass may raise the questions the sheet can foresee (missing details, choices the request leaves open) as one batch, so the run does not stop for each one later. The prompt is told to ask only blocking questions it cannot answer by reading, to recommend one option with a reason, and to put the rest in `assumed`.
- **Timeouts.** A blocking ask waits as today (`ANSWER_WAIT` = 15 min in `execution.rs`), then the mission becomes Waiting with a notification; it is not ended. A non-blocking ask turns into an Assumption card at once.

### 4.6 Agenda service (the left rail's data)

```rust
// crates/desktop/src/agent/agenda.rs (new)
pub(crate) struct AgendaItem {
    pub id: String, pub kind: AgendaKind,  // NeedsYou | Running | Event | ScheduledRun | Reminder | Routine | Interrupted
    pub title: String, pub when: Option<Moment>, pub status: Option<String>,
    pub source: AgendaSource,              // mission id, schedule id, calendar event id, routine id
    pub actions: Vec<AgendaAction>,        // Open, Prepare, RunNow, Pause, Done, Snooze, Resume …
}
```

- **Reminders reuse schedules.** `browser_core::schedule::Repeat::Once { at }` already exists. The plan adds `Schedule::kind: Task | Reminder` (serde default `Task`; add it to `profile/changes.rs`'s commit list as AGENTS.md rules require), allows `sites` to be empty for reminders, and adds `Reminder` actions: **notify** (default) or **run the prompt**. A due reminder posts a notification and a Needs-you or Upcoming item with *Done*, *Snooze 10 min / 1 h / tomorrow* and *Start a mission*.
- **Agent tools** (`sidebar/agent/tools/agenda.rs`, new): `reminders.create {text, at, repeat?}`, `reminders.list`, `reminders.done {id}`, `routines.create {name, prompt, repeat, sites}`. Every write goes through an **Approval** card ("Create reminder Fri 15:00: Renew passport?"), so the agent can say "remind me…" for the person without a silent change.
- **Calendar.** `services/google/data.rs` already reads upcoming events when Calendar is connected. A cache (`agent/agenda/calendar.rs`) refreshes every 15 min and on window focus, keeps the next 48 h in memory only, and never runs in private windows.
- **Scheduled tasks.** Next occurrences come from `schedule::due` math (pure, tested). The last result comes from `ScheduleState` (`RunRecord`, `RunStatus`). Needs-you items come from `window/scheduled`'s waiting approvals.
- **Ordering.** Needs you (oldest first), Running (newest first), Upcoming (by time), Reminders (due first), Routines (next run first).

### 4.7 Preview service (the right pane's frames)

Frames come from three sources, in order of preference:

1. **The run's own looks.** `TabBrowser::observe` already captures a JPEG for each look. The run thread sends a copy scaled to at most 480 px wide as `RunEvent::Frame`, with the last cursor point. This costs no extra capture, and it is live at the pace of the steps (3 to 15 s).
2. **Between looks.** While the right pane is on screen, the service asks `PageRequest::Screenshot` of the mission's active parked tab at most once a second, with a 2 s timeout. It skips the request when a look happened less than a second ago.
3. **Linux.** Offscreen frames from `engine.take_frames` (`viewport/offscreen.rs`) when that is the page's renderer.

Frames are coalesced to the latest one per tab and dropped while the pane is hidden. They are never written to disk except by the harness's own run folder (unchanged). The engine side lives in `window/agent_pages.rs` and the engine adapter, as `AGENTS.md` asks: frame buffers stay inside the adapter.

### 4.8 Model transport

- **Measure first.** Each call's start-up time, first byte, total, and cache read and written go into the model trace (`N.model.json` has `latencyMs` today) and into `Mission::metrics`. Settings > Agent shows the measured median step time per transport.
- **Plan transport (`claude -p`):**
  - **Warm spare.** While the actions of step *n* run, start the program for step *n+1*, with the same arguments and `--system-prompt-file`, waiting on its input. Send the prompt when it is ready. Throw the spare away if the system prompt changed. This takes the start-up and sign-in read off the critical path.
  - **Adaptive effort.** Use `low` for routine steps. The harness's own trouble signals raise it for the next step: a stale screen, a failed step, a `done` sent back, a stop held, an escalation. Planning and summaries run at `low`.
  - **Priority.** Driving calls first in the program slots (§4.4).
- **Keys stay first-class.** When a key is present the driving model goes through it, about 2.5× faster per call by today's numbers. Settings says so plainly ("On the plan, a step takes about 7 s; with a key, about 3 s"). The owner decides the default (§10).
- **Hard deadline.** If no answer has come in 90 s, the call is stopped (the program is killed), then escalated to the stronger model when one is set, or the mission becomes Stalled with *Keep waiting*, *Try again* and *Stop*.

### 4.9 Harness changes (`sid-harness`)

| # | Change | Where |
|---|---|---|
| H1 | **Green baseline**: fix or quarantine (with a reason) the 17 failing lib tests; run `cargo test --lib` in CI | `sid-harness/.github` (new), tests |
| H2 | **History that grows slowly.** Only the newest look keeps its page map and picture. Older turns keep the message, the actions, their results and the observation sentence. Fold in large chunks with hysteresis (at most about 1 fold per 10 steps). Set the budget from the model's window minus the measured fixed prompt. Keep the prompt's front stable: system, task, skills, folded summary, turns, then the current look | `history/memory.rs`, `history/fold.rs`, `engine/run.rs` `Config`, app `history_budget()` |
| H3 | **Fewer skills per run.** Offer the top 5 by the sheet and route, and give the rest by name on request | `person/skill.rs`, intake |
| H4 | **Ask protocol v2** (§4.5) | `llm/model.rs`, `llm/model/schema.rs`, `engine/run/question.rs`, `act/ask/validate.rs` (new) |
| H5 | **`Agent::restore(state)`** from `state.json` (v1 → v2 with the open asks) | `engine/state.rs`, `engine/session.rs` |
| H6 | **Phase events**: `StepPhase::{Observing, Deciding{model}, Acting{n}, Checking, Waiting}` with start times, for the header and the watchdog | `engine/run.rs`, `engine/run/model_step.rs` |
| H7 | **Golden replays**: rebuild a recorded run from its folder (the model replies from `N.model.json`, the looks from `N.page.txt` and `N.jpg`) and check the same actions and end | `src/testing.rs`, `tests/replay.rs` (new) |

Every harness change ships with a version bump of the crate and a `Cargo.lock` pin in `sid` (`AGENTS.md`: build on the published crate). A local `[patch]` is for development only and never ships (see the 1.27.0 and 1.27.1 builds).

### 4.10 Watchdog, Stop and crash containment

- The run thread sends `Phase` heartbeats. The supervisor marks a mission **Stalled** when a phase lasts too long:

  | Phase | Limit |
  |---|---|
  | Deciding | 90 s |
  | a page request | 15 s |
  | an action batch | 60 s |
  | Observing | 30 s |

  The header then says what it waits for and offers Keep waiting, Try again (stops the call or request and redoes the step) and Stop.
- **Stop is heard at once** everywhere. `Watched` already stops waiting for a model (`watch.rs`). Add killing the plan program in flight, and closing the research tabs (exists).
- `catch_unwind` around the run thread's job (`sidebar/agent.rs` `Run::start`). A panic becomes `Finished(Err("Sid hit a bug and stopped this mission. The run folder has the details."))` and a `crash.txt` in the leg folder. The pumps lose `unreachable!`.
- The mpsc channel stays unbounded for events that matter. Frames go through a separate latest-value slot so they cannot pile up.

### 4.11 Privacy and safety

These do not change: secrets never reach the model; irreversible kinds always ask unless a kept grant covers them; scheduled runs stay on their sites and ask the owner (`schedule::policy`); private and Tor windows keep nothing.

New rules:

- **Mission logs:** nothing from private or Tor windows.
- **Previews:** never on disk.
- **Approval cards** show what is typed into a field only as its label, and never a vault value.
- **Calendar data:** memory only.
- **Reminders and routines the agent creates:** always need an Approval card.

### 4.12 Module layout (every code file ≤ 500 lines, AGENTS.md)

```
crates/desktop/src/agent.rs                      mod list, the supervisor's public face
crates/desktop/src/agent/mission/{model,event,reduce,store,resume}.rs
crates/desktop/src/agent/host.rs + host/{translate,slots,watchdog}.rs
crates/desktop/src/agent/ask.rs + ask/{protocol,broker,map}.rs
crates/desktop/src/agent/agenda.rs + agenda/{sources,calendar,reminders}.rs
crates/desktop/src/agent/preview.rs
crates/desktop/src/sidebar/agent/tools/agenda.rs  the agent's reminder/routine tools
crates/agent-home/src/workspace.rs + workspace/{snapshot,intent}.rs       plain data in, intents out
crates/agent-home/src/workspace/left/{today,needs_you,running,upcoming,reminders,routines}.rs
crates/agent-home/src/workspace/center/{switcher,stream,step_group,composer}.rs
crates/agent-home/src/workspace/right/{context,previews,result}.rs
crates/agent-home/src/cards.rs + cards/{ask_card,options,approval,handoff,secret,keep,assumption,style}.rs
                                  one set of cards, drawn by both views with a CardStyle from each
                                  view's palette; replaces sidebar/ask/cards.rs and the chips of
                                  home/live/questions.rs
crates/browser-core/src/schedule/{repeat,state}.rs  + Schedule::kind (Reminder)
sid-harness: llm/model.rs, llm/model/schema.rs, engine/run/question.rs, act/ask/validate.rs,
             history/{memory,fold}.rs, engine/{state,session}.rs, src/testing.rs, tests/replay.rs
```

Since 2026-12-14 the `crates/desktop/src/agent/…` lines above are `sid-harness/src/mission/…` (`docs/agent-core.md` §2 and §3). The desktop keeps the views, the previews, the agenda's sources and the CEF page port.

`agent-home` stays free of `desktop`. It receives `WorkspaceSnapshot` (plain data: missions, agenda, frames as `Arc<RenderImage>`) and emits `UserIntent`, as `LiveRequest` does today. Every new user-visible string gets Korean in its own table file (`locale/ko/…`, chained with one `mod` and one `.or_else`), or the coverage test fails.

## 7. How it is tested (no app control)

- **View parity** (the rule of §3.0): one scripted mission, driven once through the panel's intents and once through Full Agent's, must give the same `Command`s and the same mission snapshot, apart from `started_in`.
- **Pure units:** `reduce`, `translate` (variant coverage), ask validation and mapping, the agenda merge, the reminder due math and snooze, slot priority, the watchdog limits, and the transport's arguments and warm spare (fake program).
- **GPUI tests** (`gpui` `test-support` is already a dev-dependency of `desktop`): the workspace drawn from fixture snapshots at three widths, and each card kind, click and type to the emitted intent.
- **Harness:** golden replays, the existing `browser_tasks` Chromium tests (manual where Chrome is missing), and the green `--lib` baseline.
- **The owner's hand checks,** and the numbers of `packaging/agent_runs.py` before and after a change to the loop.

## 9. Risks

| Risk | Mitigation |
|---|---|
| Parked pages cannot be captured on macOS (C4) | Frame source 1 needs no capture. The fallback is honest map-only plus a note |
| The Claude plan program changes its flags or terms | Keys stay first-class. The transport is behind `ports::Model`. Tests pin the arguments (exists) |
| Harness changes shift its behavior on sites | Golden replays plus the Chromium tests. The harness's no-site and no-benchmark rules stay |
| Several sessions in one checkout | Lanes with disjoint files. New modules land unwired first. Small commits of your own files only |
| Event volume (frames) | Latest-value slot per tab, nothing logged, nothing requested while the pane is hidden |
| Mission logs grow | Steps are folded in the log. Logs are kept 30 days, or 200 missions, whichever is larger (a setting later) |
| Privacy of previews and logs | §4.11 rules, with tests for private windows |

## 10. Decisions for the owner

1. **Reminders:** a kind of scheduled task (recommended: reuses `Repeat::Once`, the scheduler and the notifications; Aside does the same), or a separate list? **Decided 2026-12-15: a kind of scheduled task.** Done in app 49ff8d3 (1.73.0) and 37a1d01 (1.74.0), on harness 202a3f2 and c29b5a5: `ScheduleKind::Reminder` (no sites, never runs), `ScheduleState::reminded` (told once, Done, snooze an hour or to 9:00 tomorrow, told again when a snooze ends), a notification when one comes (late or not), Settings > Agent adds and edits them, Full Agent's Today lists one that came under Needs you (Done, In 1 hour, Tomorrow, Make it a mission) and the others under Reminders, and a run is given `browser-reminders` and `browser-reminder-add` (asked first) for "remind me…". Not yet: the iPhone (it keeps no schedules), and an inline ＋ on the rail.
2. **Messages while Sid works:** Steer by default (recommended: today's behavior, and the run already takes them mid-step), or Queue by default like Aside? **Decided 2026-12-15: they go to the mission the conversation shows (steer); New mission starts another beside it (§12.2).**
3. **When the host window closes during a mission:** pause it as Interrupted and resume it in another window (recommended: simple and safe), or keep a hidden host window so it goes on?
4. **Driving model transport:** when both a key and the Claude plan are set, use the key for driving (recommended for speed: 2.7 s vs 6.8 s a call) and the plan for the rest, or the plan for everything?
5. **The animated hero and the neural canvas:** keep them as a small avatar in the top bar with a still backdrop (recommended: battery and CPU), or keep the full stage? **Decided 2026-12-15: the stage stays, as the board of §12; it gives room to the conversation and folds to one line.**

## 11. 2026-12-15: the owner's four asks, on the harness-first core

Looking at Full Agent on 1.64.2, the owner asked again for the workspace of §3, and for one thing it lacked:

> "Should show profile name, image at top right, right? And also, there should be left side for upcoming something like ..... for routines, regularly or upcoming work. Additionally, there should be functionality of preview tab. … Also you should make card system for question ask... show recommended options with free option. Like claude let user choose while decision making in coding"

Three of the four are §3.2's Today rail, §3.4's previews and §3.5's cards. The fourth, the person's profile in the top bar, is new. Since 12-11 the mission core moved into `sid-harness` (`agent-core.md`, H0 to H4), so this section says where each piece is built now. Where it differs from §4, this section wins.

### 11.1 Aside on 2026-12-15

Read from `docs.aside.com`: `help/tasks.md`, `help/how-aside-works.md`, `help/browser-basics.md`, and the `changelog/components.md` and `changelog/native.md` changelogs.

- **Previews.**
  - Agent Activity (the tab icon at the top left) lists every task working in a tab, each with a live preview and the agent's cursor drawn on it.
  - A task's details show its tabs with the same live preview.
  - Hovering a running task in the sidebar previews its active tab.
  - A screen handoff card lets the person take control in the live preview, then hand it back.
- **Question cards.**
  - A custom answer is always allowed on the agent's questions, and it is typed in the same composer as messages.
  - Multi-select questions use checkboxes. A custom answer stays when the person switches between choosing and typing, and the last single choice submits with Enter.
  - Question prompts have a cancel action and default custom answers.
  - Confirmation and approval cards offer only their fixed choices.
  - Pending questions and permission requests show in task previews, and can be resolved from the new tab page.
- **Routines and upcoming work.**
  - The new tab page has compact Chats and Routines tabs with unread badges. Routines lists every saved routine, active ones first.
  - The sidebar lists tasks, each with where it came from, with density and sort options and pinned tasks.
  - Notifications are kept for Needs attention, Task completions and Routine completions.
- **Profile.**
  - A profile has a name, an icon (one of 320) and a color, changed from the profile menu.
  - The profile controls stay fixed in the sidebar while the tabs scroll, and the new tab page keeps account badges in place.

### 11.2 What Sid has today

| Ask | Today | Gap |
|---|---|---|
| Profile at the top right | `agent-home/src/top_bar.rs` `avatar_badge` draws the fixed letters "AK". The profile's name, color and account picture exist in `browser_core::ProfileIdentity` (`picture` is a base64 PNG, made by `services/profile_picture.rs`) | AgentHome is never told the window's profile |
| Left side: routines and upcoming work | `agent-home/src/today.rs` is drawn only with `SID_DEMO=1`, from the fixtures in `data/today.rs`. Schedules live in `browser_core::schedule` (repeat, due, state), and the desktop runs them (`window/scheduled`). Google Calendar events are read in `services/google/data.rs`. The iPhone has none of these | No agenda reaches any view |
| Preview tab | Each look captures a JPEG in the harness (`browse::Look`), but the frames go only to the run folder. The mission card's **View** focuses the mission in the right pane | No frame in any view, and no take-over |
| Question cards | The model writes `question {text, about, options: [string], private}` (`llm/model/schema.rs`, `Asking`), and `Question::options` are plain strings. Full Agent draws chips (`home/live/questions.rs`), the panel draws cards (`sidebar/ask/cards.rs`), the iPhone draws its own decision card | §4.5's Ask protocol v2 is not built: no recommendation, no reason, no Other on any card |

### 11.3 Where each piece is built

- **Ask protocol v2: in `sid-harness`.**
  - §4.5 as written: `Asking` v2 and the schema, where `question.options` become objects `{label, detail, recommended}` and plain strings are still read; `Choice` in `Question`; `act/ask/validate.rs`; the prompt guidance.
  - The mission protocol: `Ask` carries the choices. An option is answered with `Intent::Answer` and its label, Other with `Intent::Answer` and the typed words, and "Let Sid decide" with the recommended option.
  - Approval kinds keep only their fixed choices, as Aside's do.
  - Every view draws the same card from `MissionSnapshot`: one GPUI card component in `agent-home` for the panel and Full Agent, and one SwiftUI card for the iPhone's simple Sid and agent home. The bridge's `MobileMission` carries the choices.
- **Previews: the harness hands frames out, the platforms keep and draw them.**
  - After each look, the harness tells the host the frame (`Told::Frame { tab, jpeg, cursor }`). Frames are not written to the mission log.
  - The platform keeps the latest frame of each tab in memory, and draws it in the mission card (Agent Tabs) and on a handoff card.
  - Between looks, the platform may refresh a frame itself: on the desktop a CEF screenshot of the parked tab (§4.7), on the iPhone `takeSnapshot`. It never does so while the preview is hidden.
  - Take over opens the tab, and the run waits as it does for a handoff.
- **Today rail: the harness orders it, the platforms feed it.**
  - A harness `agenda` module merges the missions (Needs you, Running, Interrupted) with items the platform feeds: the next runs of scheduled tasks from `browser_core::schedule`, calendar events and reminders. It orders them as §4.6 says.
  - The harness does not depend on `browser-core` (`agent-core.md` §2), so the platform turns its schedules into plain items.
  - The desktop comes first. The iPhone gets a Today section in its agent home once it has schedules.
- **Profile badge: in each platform.**
  - The desktop tells AgentHome the window's profile: name, color and picture.
  - The badge shows the picture, or else the initials on the profile's color, with the name beside it in wide windows. A click opens the same profile menu as the browser toolbar's.
  - The iPhone's agent home shows its signed-in account the same way.

## 12. 2026-12-15: the board (the owner's redesign), drawn from the harness

The owner looked at three designs on the canvas (claude.ai/artifact/DcsJDRUvLUrD1PG9Ncwvfg) and chose the third, "the board": the three columns stay (Today left, Sid and his links in the middle, Missions right), the first state is clean, the links are drawn as a circuit. They asked for it to be built for real on the harness, with the tab preview and the person's part in a run (take over, give back, answers) working.

### 12.1 The rule

**`sid-harness` is the brain.** Full Agent, the agent panel and the phone's views are views of it. Nothing that decides for the agent lives in a view: when a new design needs new agent behaviour (the person stepping into a run, what a typed word means, which resource is in use), the harness changes, and every view gets it. A view draws what the harness says and sends back what the person did.

What follows from it here:

- Full Agent draws each mission from its `MissionSnapshot` (the harness's reducer, `mission::apply`), not from a second model built by replaying changes in the view. The view's own state is what is only on screen: which card is picked, which panel is open, a hover, a scroll.
- What the person does goes back as the harness's `Intent`, to the mission it is for, and `mission::intend` decides what it means. The composer sends `Intent::Type`; a card sends `Intent::Answer`, `Skip`, `Fact`, `Keep`, `Continue`, `Stop`, `TakeOver`, `GiveBack`.
- What every view of missions-as-cards needs is derived once, in the harness: `mission::board` (12.3).
- Full Agent's demo is removed (it was offered with `SID_DEMO=1`): it was a pretend agent in the view (it classified orders and played plans), and the old screen with it. **Decided by the owner 2026-12-15.** The sloth clips go with it; Sid is the product's mark (the face, no tile) until the new animation comes. `SID_DEMO=1` still gives a first run its sample tabs and bookmarks (`window/profile.rs`): that is the browser's, and no agent.
- **No picking of resources by hand** (the owner, 2026-12-15): which memory, skill or app a mission uses is the agent's choice. A node shows what it is and its state; it is not a control.

### 12.2 Decided on the way

- **Lines:** circuit (orthogonal, rounded corners). The synapse style of the prototype is not built.
- **§10.2, messages while Sid works:** the conversation shows one mission, the one picked, and the composer speaks to it: while its run goes on the words steer it or answer its question (`Intent::Type`, today's behaviour), and after it ended they begin its next run. **New mission** starts another one beside it. **Decided by the owner 2026-12-15.**
- **Several missions at once:** each Full Agent mission is the chat of a tab of its own, as before; the window now keeps a list of them where it kept one.
- **§10.5, the hero:** the stage stays, as the board. It gives room to the conversation as that grows, and folds to one line on request.
- **Humor** leaves the top bar: it only changed the demo's replies.
- **A mission's next run begins in its own tab.** Words typed after a mission ended, and a detail or a yes-or-no answered after its run ended, begin a run in the mission's chat (the harness says so, `Effects::begin`). The window brings the mission's tab to the front behind the view first, so that the run begins in the tab in front as every run does; a run it begins from Full Agent takes none of the tabs given to the panel as reference.
- **Take over shows the tab with its chat beside it:** the browser comes forward on the run's tab with the agent panel open, where Give back is. The card in Full Agent gives it back too.
- **A card leaves by its ×,** once no run of its mission goes on. Its chat stays with its tab. A mission whose tab closed, or whose chat began anew in the panel, leaves the list by itself.
- **What was not done is said in a line at the foot of the screen:** the harness's refusal (words typed where a decision's buttons are meant, a private value that is entered on the page), or why a run could not begin. Words that could not begin a run are put back in the composer.
- **Calm** stills everything: nothing drifts, flows or slides.

### 12.3 `mission::board` (harness)

One module, pure functions over snapshots, serializable as it is for the phones:

- `card(&MissionSnapshot) -> Card`: the state every view words the same way (`Idle`, `Working`, `NeedsYou`, `Taken`, `Done`, `Failed`, `Stopped`, by the rule the agenda already uses for Needs you), the step it is at, the stages done of the plan, whether the tab can be taken over or the run stopped, the trail (each step with the resources used under it), and whether it is only talk so far.
- `wires(&MissionSnapshot) -> Vec<Wire>`: each resource of the mission and its state: `Asking` (an open question asks leave to use it: a vault detail, a tool grant), `Active` (begun and not ended, in a run at work), `Used`.
- `mood(missions) -> Mood`: what Sid's own line says across missions: needs you, waits (the tab is taken), works (and at what), idle.
- `MissionSnapshot::can_take_over`, which `intend` uses too.

### 12.4 The view (`crates/agent-home`) and the window (`crates/desktop`)

*The screen below (top bar, Today and Missions panels, the board with Sid and its traces, Calm and Dark) was replaced on 2026-12-18 by the canvas's own layout: §13. What the view is handed and what it sends back is as written here.*

- The window hands the view its Full Agent missions whenever one changes: for each its key (the chat's number), its snapshot, the picture of its tab at the run's last look, and the pictures its run made. The view asks for nothing else of a mission.
- Top bar: the Today and Missions toggles at its ends, Sid, **Agent | Browser**, Calm, Dark, the profile.
- Today (left) and Missions (right) fold away. Today opens when something in it needs the person; Missions when there is a mission. The first state shows Sid, his line and the composer.
- The board: Sid's mark, the resources of the profile as nodes in two staggered columns (memory and details left, skills and apps right), a trace from each resource of the missions in view to Sid (lit and flowing while in use, amber while Sid asks leave), a trunk to Missions while a run is on, a trunk from Today while something there waits. A hover says what a node is.
- Conversation: the picked mission's lines as the harness keeps them: the person, Sid, a question (its card while it is open; once it is answered, Sid's question and the person's answer are two lines), an offer to keep, a yes-or-no, a picture, the answer a web search drafted (while it is checked on its page, and once the page held it), and the pages an answer drew on, which open in the browser. An answer can be copied. The composer is under it, and says whom its words go to: the mission shown, a question whose card sent the person there for their own words, or a new mission.
- Mission cards: one open at a time (the one the conversation shows; while the person begins a new mission, the one that most wants them): the tab's picture, Take over or Give back, Continue, Open tab, Stop, the trail. A card of a mission that ended shows its last words, Open tab, and Run again (Try again after a failure or a stop).
- The window (`sidebar/full_view.rs`) keeps the numbers of its Full Agent missions and each one's last preview. At every tick it compares how far each snapshot is with what it last handed in (`sync_full_missions`), so a change from anywhere reaches the view: the run, the panel, the Today rail, a tab closed. `LiveRequest::Tell { mission, intent }` goes to `act_on_mission_with` in the mission's chat; the rest of a request is the window's own (a new mission in a blank tab, showing a tab, opening a link, taking a card away).

## 13. 2026-12-18: Full Agent drawn as the Astryx canvas

The owner asked for every part of Sid to be drawn as the Astryx canvas draws it (claude.ai/artifact/M1JWsTZScAgiGuWPjaUexu; Settings first, then the tabs, the agent's panel and Full Agent), all in GPUI, and the old drawings gone. Full Agent was the last. `crates/sid-harness` is untouched: the card (`board::Card`), the wires and the snapshots are what they were.

### 13.1 The screen

A row of three: the rail, the middle and the right side. The window's own look decides the theme and the ground (`AgentHome::set_look`, called by `BrowserWindow::render`): the colour of its space is the ground, and the screen has no switch for dark or calm.

- **Rail, 268 wide** (only when the window is at least 1040 wide; narrower, the way back to the tabs is at the left of the header). Its first row has the traffic lights' room, the drag area and **Tabs**, which goes back to the browser. Under it: "Your day", the weekday, the date and the time, three counts (events left, reminders, missions) and the lines of the day in the harness's sections, each with its hour, its mark (a square for an event, a round mark for a scheduled task, a ring for a reminder, a dot for what the agent has to do with), what it offers, and a red line where now is.
- **Header, 40 high**, over the page: Sid's mark, the title of the mission shown (or "Your desk"), its state, and what a run at work allows: Take over or Give back, Continue, Open tab, Run again, Stop.
- **Wires, 70 high**: the resources the mission shown uses, one pill each, with a wire down to a bus above the page: blue and flowing for what is in use, amber and dashed for what asks leave, green for what was used. A node is no control (§12.1). Without a mission, no wires.
- **The page**, from 120 under the top to 140 above the bottom: the tab of the mission as its run last saw it (a ring of the mark's colours stands round it while the run works, and an amber line while the person has taken it), or, with no mission shown, the desk: a greeting, what is next in the day, and three ways to begin.
- **The missions**: a row of cards, 124 high at the foot, one for each mission and one that begins a new one. The picked one has an ink ring.
- **The panel at the right, 420 wide**: the agent's panel as the browser's side has it: the conversation of the mission shown, with the run's card after the person's first words, and the composer. A button in its header goes back to the sidebar of the browser.
- **The person** (profile) is above the panel.

Nothing moves. The ring and the wires stand still, the panel does not slide, and the screen is drawn when something changes, when a note's time is over and once a minute for "how long ago" (`home/motion.rs`, `docs/ui-cpu.md`).

### 13.2 What went

The top bar, the Today and Missions toggles and their sliding panels, the board (Sid in the middle, its two columns of nodes, the traces, the fold, the strokes' cache), Calm, the screen's own dark switch, its cool glass theme, and the backdrop. A mission's card in the Missions panel is now its card in the row and its page; the old "ended" box is the conversation's last line.
