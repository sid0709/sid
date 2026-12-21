# The agent sidebar, drawn as the canvas draws it

The owner wants the agent sidebar to look and behave like the one on the design canvas (board Main), "mostly completely
same", and set one condition on 2026-12-21: making the interface richer must not affect the agent's quality in any way.
This is the plan. Nothing of it is built yet.

## 1. The rule

The sidebar reads what a run tells. It adds nothing to what a run is told, asked or shown, and does not slow it.

- No change in `sid-harness`: no prompt, schema, field or model call, and none for the screen's sake either.
- Nothing on the screen is made up. A plan, a count, a price or a result is shown only when the run gave it or the
  window knows it.
- A part of the canvas that needs words the agent does not give is left out (§4).

## 2. Every way from the sidebar to the agent

A run never waits for the sidebar to show something: `Told` goes over a channel and carries no reply. These are the ways
that do exist, found by reading the code on 2.14.0.

| Way | Today | How it stays as it is |
| --- | --- | --- |
| What the model reads and writes | All of it is in `sid-harness` | Not edited. No model call is added |
| What the next run is told of the chat | `Run::start` takes the thread (`Chat`), never the panel's `transcript` | New fields go in the transcript only. Test: a chat saved with them hands on the same thread |
| What a button says | `Intent` → `intend` → `RunCommand`. An answer goes to the run word for word. **The permission buttons send their own words** (`answer_agent(&id, text, allow)`), so rewording one changes what the run hears | Intents and words stay. What a button shows and what it sends are kept apart, and tests pin what is sent before anything is redrawn |
| The request itself | A suggestion's text is put in the field and becomes the request | The texts stay as they are |
| The size of the page | The panel's width (400 px and 8 px of room on each side) sets the page's viewport | The canvas's panel is 400 px too. `box_width` is not touched; its test stays |
| How soon a page request is answered | The window's thread answers them, once a tick (10 ms while a run works). Drawing uses the same thread | §5.3: fewer rows than today, and nothing that moves draws the window again. Measured (§7) |
| The keyboard | A field that takes it blurs the page (`Engine::focus(false)`) | No card takes the keyboard by itself, as today |
| Whether the run's tab is in front | Decides whether the cursor is drawn on the page | The sidebar never changes the tab by itself. "Show its tab" is a press, the same as a click on the tab |
| Holding a run | Take over holds it. Give back also tells the model that the page may have changed | The same two buttons. The canvas's Pause is not built |
| What Sid keeps of the person | The Memory Vault is told to every run | The Memory tab shows it. Editing stays in Settings |

## 3. What the canvas shows, and what fills it

From the runs and chats saved on the development Mac (numbers only): 114 runs, of which 18 had a plan (2 or 3 stages each)
and 5 asked a question (1 with answers to pick). A run says a median of 7 different lines, 45 at the ninetieth
percentile and 117 at most. A line is 64 characters at the median, 138 at the ninetieth percentile, 659 at most. The
panel's own lines of activity were 5,757, and nearly half of them (2,715) are one of 32 that come back again and again,
such as "Waiting for the page" (618 times).

| On the canvas | Filled by | Result |
| --- | --- | --- |
| Header, tabs, bubbles, composer | What the panel has | Same |
| Run card: title | The line the run already writes for the person about what it understood (§5.2), on two lines, whole when the card is open. Without one, the first line of the request | Same |
| Run card: status | `board::Card::standing`, and the time | Same |
| Run card: steps | What the run says as it works (`Told::Progress`, §5.2). The same line again is the same step | Same look, in the agent's own words |
| Run card: what it does now | The last tool label (`Told::Action`) under the step it is at, replaced in place | Same |
| Run card: site chip | The address of the run's tab in the window's tab strip. Nothing is asked of the page | Same |
| Run card: progress bar | The stages of a real plan, one segment each. No plan, no bar | Same for runs with a plan |
| Stop, Watch in Full Agent | What the panel has | Same |
| Follow on screen | A press that brings the run's tab to the front | A button, not a switch |
| Question, permission, private detail, hand over | What the panel has: question, reason, answers with their details, the recommended one | Same frame; see §4 for what goes in it |
| Answer, sources, "Remember this?" | What the panel has | Same |
| Run again | The same request through the same `submit` | Same |
| Save as routine | Opens Settings' form with the request in it | Same |
| Memory, Routines, Reminders | The vault (to read) and `schedules::state`, with the actions Settings has today | Same |

What the panel has and the canvas does not is moved, not removed:

| Today | Goes to |
| --- | --- |
| The money left on the key | Stays in the header |
| Download logs, Earlier chats, New chat, History, Runs | One ⋯ menu in the header |
| Model, how much the person takes part, microphone, tabs as reference | The composer, as now |
| How long a task took and its cost | The foot of its run card |
| Lines about the memories, skills, apps and tools a run used | Under the step that used them, one for each instead of one for its start and one for its end |
| Copy | Under a message, while the pointer is on it |

The mark stays Sid's logo. Buttons stay rounded rectangles.

## 4. Left out, because the agent would have to do more

- A result under each step ("14 lamps compared"), and "What changed" with Undo.
- Colours, photos, prices, facts and calendars in the answers to pick. An answer has a name, a detail and whether it is
  recommended. A date or a price that is in those words is shown as they say it.
- Picking several answers, and a list of changes approved one by one.
- "3 of 7" for a run with no plan.
- The line "asks before changing your things": it is not true in Auto. The line under the field says what the chosen way
  of taking part does.

Any of these would be a change of the agent, with its own plan and its own measure of the agent's quality. None is part
of this one.

## 5. How it is built

### 5.1 The record stays; the card is a way to draw it

`transcript` stays the record of a chat, in the same order and the same words. The exported `conversation.md`, the debug
relay and the saved chats read it as today. A pure function in `agent-home` groups the lines of a run into a card, and
the card's view is there too, beside `choice_card`, which both desktop views already share. That crate has no run, page,
key or profile to reach: it is given values and hands back what was pressed.

### 5.2 What each line is

`Told::Progress` (the agent's words) and `Told::Action` (a tool's label) become the same change of the mission, so today
every action shows twice. The window still sees which it was when it hears the event (`BrowserWindow::hear`), and marks
the line there. The loop above it that answers the run (`poll_chat_run`) is not edited. A saved line gets the mark as a
field with a default, so old chats open as before.

- **A step** is a line of `Told::Progress`. Three of those are no step but a state, and show as what it does now:
  "Waiting for the page to load", "Writing a reply" and "Drawing the picture". They come from the table of words, so the
  view knows them by the same entries.
- **What it does now** is the last label. In the open record all of them are there.
- **The title** is the note whose detail has a "Starting at" or "Done when" line (`conduct/steps.rs`), known by the same
  entries of the table. It is not simply the first note: of the 101 saved requests that got a note, it came first in
  92, and the others began with a web search or a model that did not answer. If the harness ever words it another way,
  the title is the request, and nothing breaks.

### 5.3 What it costs the window's thread

Today each thing a run tells draws the whole window again, with every line of the chat: 25 rows at the median, 158 at the
ninetieth percentile, 482 at most in the saved chats.

- A run at work shows its last 3 steps and the one it is at. "N earlier steps" opens the rest. A finished run is its
  title, its result and one line. So the rows drawn no longer grow with the run.
- Everything that moves is drawn by the motion layer that draws the loading rings (`chrome/rings.rs`), 30 times a second,
  over a window view that is kept: the ring of several colours (arcs of one colour each, turned together), the pulse of
  the dot, the light that passes over "Working", and a new card fading in.
- Between two things a run tells, the window is drawn once a second for the count, as today.

## 6. The steps

Each step is a commit of its own, with its version, that can be taken back alone. After each one: build, unit tests, and
the owner looks at it in the app.

| Step | What | Done when |
| --- | --- | --- |
| S0 | Guards, nothing to see: tests for what every button and suggestion sends, for the thread a saved chat hands on, for `conversation.md`. `agent_runs.py` prints look and action times | The tests pass on the code as it is now |
| S1 | The run card in place of the log | One card for a run, no doubled lines, rows capped |
| S2 | Header with the ⋯ menu, the four tabs, the composer | Measured against the canvas |
| S3 | Cards that wait for the person, and the result with Run again and Save as routine | S0's tests unchanged |
| S4 | Memory (to read), Routines and Reminders | Only actions that Settings has |
| S5 | Motion | A turning ring draws neither the card nor the window again |
| S6 | Pixel pass: dark, Korean, long text, narrow windows | The owner's screenshots match the canvas |

## 7. How "no effect" is shown

1. **Nothing changed where the agent lives.** For the commits of this plan, this prints nothing. `submit.rs` and
   `mission.rs` are what a run is begun with and told; new buttons call them and do not edit them.

   ```bash
   git diff --stat <base> -- crates/desktop/src/sidebar/agent.rs crates/desktop/src/sidebar/agent crates/desktop/src/sidebar/submit.rs crates/desktop/src/sidebar/mission.rs crates/desktop/src/agent_settings crates/desktop/src/agent_settings.rs crates/engine-cef crates/browser-core
   ```

   `sid-harness` gets no commit from this plan.
2. **The same goes in.** S0's tests are written before the first redraw and are not edited after it.
3. **It is not slower.** Look and action times come from each run's `diagnostics.jsonl`. They are the parts of a run that
   the window's thread answers, and no model time is in them. Runs since 2026-12-19: a look takes 393 ms at the median and
   559 ms at the ninetieth percentile (968 looks); a batch of actions 591 ms and 2,429 ms (725 batches).
4. **The same runs, before and after.** The same requests on the build before S1 and on the builds after S1 and S5,
   through the debug relay (`docs/debug-relay.md`), on **one commit of the harness**. Different sites and models make
   runs differ, so only this pair can be compared. It costs model money, so it needs the owner's yes each time.

A step that makes a look or an action slower, or changes one of S0's tests, is taken back.

## 8. What will still look different

- The steps are the agent's own sentences, longer and less even than the canvas's, and a slow site takes its time.
- Most runs have no plan, so most cards have steps and no progress bar.
- GPUI cannot shrink a button while it is pressed, and a new card fades in without rising 8 px.
