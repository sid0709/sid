# The agent sidebar, drawn as the canvas draws it

The owner wants the agent sidebar to look and behave like the one on the design canvas (board Main), "mostly
completely same", and set one condition on 2026-12-21: making the interface richer must not affect the agent's quality
in any way.

This file holds all of it, so that the work can be taken up from here alone.

| Section | What it holds |
| --- | --- |
| 1 | The situation before S1: what was wrong and why, and how this plan was reached |
| 2, 3 | The rule, and every way the sidebar could reach the agent |
| 4 | What of the canvas will be there, what is moved, what is left out |
| 5 | The canvas measured: colours, sizes, words, motion |
| 6 | The app's code today: how a line reaches the screen, the files, who reads the record of a chat |
| 7 | How it is built |
| 8 | The steps S0 to S6, each with its files, work, tests and end |
| 9 | How "no effect on the agent" is shown |
| 10, 11, 12 | What will still look different, rules for whoever builds it, what is open or not verified |

**Status on 2026-12-22: S0, S1 and S2 are built, S3 to S6 are not.** The plan was written from the code, from the
canvas's source, and from the runs and chats saved on the development Mac, of which only numbers are given here. The
owner has used the card in the app; what came after it (§12) was not seen there yet. Line numbers are of Sid 2.19.0 and
of `sid-harness` 66e63e9.

Words used here:

- **Run**: one task, from the person's request to its end.
- **Record**: `Sidebar::transcript`, the list of entries a chat is made of.
- **Line**: an entry of the record that a run told.
- **Step**: what the agent says it does; one row of the card.
- **Label**: the words of a tool's action, such as "Scrolling".
- **Frozen**: a file that no commit of this plan edits (§2).

## 1. The situation

### 1.1 What was compared

The owner put two pictures of the canvas beside two of the app. On the canvas a mission is one card that changes in
place: its title, how it stands, its steps with a mark each, the one it is at, and a card with a question when the
person is needed. In the app the same place was a list that only grew: sentences of the agent and labels of its tools,
one under the other, below a header whose line is cut after a few letters.

### 1.2 What a run looked like before S1

Made up, with the real labels:

```text
                       Find a desk lamp under $80      the request
• Looking at the current tab                           the window's own line
• Compare desk lamps under $80 and name the best       what was understood
    Starting at https://…
    Done when three lamps are compared
• Opening the list of lamps                            the agent's words
• Opening a page                                       the tool's label, for the same thing
• Waiting for the page to load
• Scrolling down to see the rest of the list
• Scrolling
• Scrolling down to see the rest of the list
• Scrolling
The second lamp is the best of the three…              the answer
Took 1m 51s · $0.10
```

### 1.3 Why

Five causes, the heaviest first.

1. **The canvas shows a written script.** Its steps, the result under each of them, and the answers with photos,
   colours and prices are typed into the canvas's own code. A run does not tell such things: a question carries a
   label, a detail and whether it is recommended for each answer (`sid-harness/src/engine/run/question.rs:61`), and
   nothing else.
2. **Everything told became a line.** `Told::change` (`sid-harness/src/mission/told.rs:48`) turns the agent's words
   (`Progress`) and the tool's label (`Action`) into the same change, `Step`. The panel added a line for each, and
   dropped one only when it was the same as the line right before it. So most actions showed twice, and scrolling a page
   ten times was twenty lines.
3. **The panel threw the plan of a run away.** There is seldom one: `sid-harness/src/start/prompts/intake.md` asks for
   stages only when what one stage finds decides what the next does.
4. **The other view had a card, this one did not.** Full Agent draws a run from `mission::board::card`
   (`sid-harness/src/mission/board.rs:150`) with `agent-home/src/view/run.rs`: stages, one line for what it does now,
   and the lines behind "Show the trail". The sidebar listed its own record.
5. **What the canvas does not have was in the way.** The header held the money left and up to five buttons: about
   60 px were left for the line under the name, where the canvas has about 256. Text for looking into a run was in the
   chat: "Starting at…" and "Done when…"
   (`sid-harness/src/conduct/steps.rs:59`), which stand under the card's title now, and what is still there, a Copy
   button under every message and the folder of a saved log.

From the runs and chats saved on the development Mac:

| What | Number |
| --- | --- |
| Runs with a plan | 18 of 114, of 2 or 3 stages each |
| Runs that asked a question | 5 of 114: 4 for leave, 1 with answers to pick |
| Different lines a run says | 7 at the median, 45 at the ninetieth percentile, 117 at most |
| Length of such a line | 64 characters at the median, 138 at the ninetieth percentile, 659 at most |
| Entries of a chat | 25 at the median, 158 at the ninetieth percentile, 482 at most (105 chats) |
| Lines of activity in those chats | 5,757; 2,715 of them are one of 32 that come again and again ("Waiting for the page": 618) |
| Length of the line that says what was understood | 98 characters at the median, 139 at the ninetieth percentile, 185 at most |
| How long a task takes | 111 s at the median |

So it was not a matter of fonts or colours. The canvas shows a few chosen things that change in place; the app showed
everything, in the order it came.

### 1.4 How this plan was reached

Three ways were proposed on 2026-12-21. The owner's condition came after them and decided between them.

| Proposed | What it does | Outcome |
| --- | --- | --- |
| A. Draw what a run already tells as the canvas draws it | Changes `sid` only | **This plan** |
| B. A list of steps for every task | The model's first reply would also write titles for the screen | Dropped |
| C. Answers with colours, prices, days, pictures | The question's data, and what the model is told about asking, would grow | Dropped |

B and C change what the model reads and writes. What a model writes first changes what it does next, so neither can be
shown to have no effect. If one is wanted later, it is a change of the agent, with its own plan and its own measure of
the agent's quality.

## 2. The rule

The sidebar reads what a run tells. It adds nothing to what a run is told, asked or shown, and does not slow it.

- No change in `sid-harness`: no prompt, schema, field or model call, and none for the screen's sake either.
- Nothing on the screen is made up. A plan, a count, a price or a result is shown only when the run gave it or the
  window knows it.
- A part of the canvas that needs words the agent does not give is left out (§4.4).
- **Frozen files.** No commit of this plan edits these. New buttons call what is in them.
  - `crates/desktop/src/sidebar/agent.rs` and `sidebar/agent/`: the run and its browser.
  - `crates/desktop/src/sidebar/submit.rs`: how a run is begun and told.
  - `crates/desktop/src/sidebar/mission.rs`: how an answer, a stop and a take-over reach the run.
  - `crates/desktop/src/agent_settings.rs` and `agent_settings/`, `crates/engine-cef`, `crates/browser-core`.
  - Two functions in files that are edited: `poll_chat_run` (`sidebar/events.rs:29`) and `box_width`
    (`sidebar.rs:50`).

What a run can do with files, code and several tabs at once is another order of the owner's (2026-12-22), and its
commits change the frozen files and `sid-harness`: a person hands over files with what they say, and a run makes some
(§7.8). Without a file, what the panel says to a run is word for word what it was, and S0's tests are as they were.

## 3. Every way from the sidebar to the agent

A run never waits for the sidebar to show something: `Told` goes over a channel and carries no reply. These are the
ways that do exist.

| Way | Today | How it stays as it is |
| --- | --- | --- |
| What the model reads and writes | All of it is in `sid-harness` | Not edited. No model call is added |
| What the next run is told of the chat | `Run::start` takes the thread (`Chat`), never the record | New fields go in the record only. Test: a chat saved with them hands on the same thread |
| What a button says | `Intent` → `intend` → `RunCommand`. An answer goes to the run word for word. **The permission buttons send their own words** (`answer_agent(&id, answer, allow)`, `sidebar/view/questions.rs`), so rewording one changes what the run hears | Intents and words stay. What a button sends stands apart from how it is drawn, in `sidebar/sent.rs`, and S0's tests pin it |
| The request itself | A suggestion's text is put in the field and becomes the request when the person sends it | The four texts stay as they are |
| Files with a request | The chat gets copies of them, and the harness names them to the run beside the words (§7.8) | With no file nothing is added to the words |
| The size of the page | The panel's width (400 px and 8 px of room on each side) sets the page's viewport | The canvas's panel is 400 px too. `box_width` is not touched; its test stays |
| How soon a page request is answered | The window's thread answers them, once a tick (every 10 ms while a run works, `window/poll_pace.rs`). Drawing uses the same thread | §7.6: fewer rows than before S1, and nothing that moves draws the window again. Measured (§9) |
| The keyboard | A field that takes it blurs the page (`Engine::focus(false)`) | No card takes the keyboard by itself, as today |
| What a run has cost so far | The harness keeps it with each call of a model, in the run's folder | The panel reads that file (§7.5) and asks nothing of the run |
| Whether the run's tab is in front | Decides whether the cursor is drawn on the page | The sidebar never changes the tab by itself. "Show its tab" is a press, the same as a click on the tab |
| Holding a run | Take over holds it. Give back also tells the model that the page may have changed | The same two buttons. The canvas's Pause is not built |
| What Sid keeps of the person | The Memory Vault is told to every run | The Memory tab shows it. Editing stays in Settings |

## 4. What of the canvas will be there

### 4.1 Part by part

| On the canvas | Filled by | Result |
| --- | --- | --- |
| Header, tabs, bubbles, composer | What the panel has | Same |
| Run card: title | The line the run already writes about what it understood (§7.4). Without one, the first line of the request | Same look, longer words: two lines while the card is closed, whole when it is open |
| Run card: status | How the run stands in its snapshot, and the question that is open | Same |
| Run card: steps | The stages of a real plan. Without one, what the run says as it works. The same line again is the same step | Same look, in the agent's own words |
| Run card: what it does now | The last label under the step it is at, replaced in place | Same |
| Run card: site chip | The address and icon of the run's tab in the window's tab strip. Nothing is asked of the page | Same |
| Run card: progress bar | The stages of a real plan, one segment each. No plan, no bar | Same for runs with a plan |
| Stop, Watch in Full Agent | What the panel has | Same |
| Follow on screen | "Show its tab": brings the run's tab to the front. Shown while it is not in front | A button, not a switch |
| Question, permission, private detail, your turn | What the panel has: the question, the reason, the answers with their details, the recommended one | Same frame; §4.4 for what is not in it |
| Answer and sources | What the panel has | Same |
| "Remember this for next time?" | The app does not ask any more: the Memory Vault's writer keeps what lasts after the run. The panel says what it kept, with Undo (`sidebar/ask/cards/remembered.rs`) | The canvas's look, for a card that says "Remembered" and offers Undo |
| Run again | The same request through the same `begin_agent_run` | Same |
| Make it a routine | The Routines tab's own form, with the request and the site of the run's tab in it (§8, S4) | Same |
| Memory, Routines, Reminders | The vault (to read), the profile's schedules and `app::schedules::state`, with the actions Settings has today | Same look; Memory is to read |

### 4.2 What the panel has and the canvas does not: moved, not removed

| Today | Goes to |
| --- | --- |
| The money left on the key | Stays in the header |
| Download logs, Earlier chats, New chat, History, Runs | One ⋯ menu in the header |
| Model, how it sees the page, how much the person takes part, microphone | One quiet line under the field |
| The tab a task goes to | The header's line ("Sees…") and the run card's site chip |
| How long a task takes and what it costs, while it is on and after | The foot of its run card; while it is on the header's line too |
| Lines about the memories, skills, apps, tools and keys a run used | A chip under the step that used them, one for each instead of one line for its start and one for its end |
| "Starting at…", "Done when…" | Under the title, when the card is open |
| Copy | Under a message, while the pointer is on it |

### 4.3 What stays the app's own

- The mark is Sid's logo, not the canvas's mark.
- Buttons are rounded rectangles with a menu's corners. The canvas's pills keep their height and padding and lose
  their round ends. Dots, switches and avatars stay round.
- The words of the answers to a permission: "Allow for this task", "Allow this call", "Don’t allow". The canvas's
  "Allow once" and "Always allow" are not answers a run knows.

### 4.4 Left out, because the agent would have to do more

- A result under each step ("14 lamps compared"), and "What changed" with Undo.
- Colours, photos, prices, facts and calendars in the answers to pick. A date or a price that is in the answer's words
  is shown as they say it.
- Picking several answers, a list of changes approved one by one, and the bag before a payment.
- "3 of 7" for a run with no plan.
- "From your Memory: …" on a question: a question does not say which memory it comes from.
- "I couldn’t open {site}" with ways on to pick from: a run that cannot go on ends and says why.
- "Ask me tonight", and Pause.
- "Asks before changing your things" under the field: it is not true in Auto. The line there says what the chosen way
  of taking part does.

## 5. The canvas, measured

Sizes are in px. "13/18" is a size of 13 on a line of 18. A colour with a number is that colour at that strength. CSS
blurs a shadow with half the radius it is given and GPUI with the whole: `design_tokens::shadow` halves the canvas's
number.

### 5.1 Colours

| Where | Light | Dark | Token |
| --- | --- | --- | --- |
| Text | `#15110C` | `#F2EDE6` | `ink` |
| Second text | `#445564` | `#B6BFC8` | `ink_secondary` |
| Third text | `#6A7785` | `#8E99A5` | `ink_tertiary` |
| Icons | `#4E606F` | `#A6B1BC` | `ink_icon` |
| Ring of a step to come, radio that is off | `#A4B0BC` | `#6A7480` | `ink_disabled` |
| Card | `#FFFFFF` | `#272420` | `card` |
| Box on a card, card that waits | `#FBF9F5` | `#2D2A25` | `panel` |
| Waiting: words, dot, wash | `#753F07`, `#E2A400`, .16 | `#F3CA7C`, `#EEB63F`, .208 | `waiting`, `waiting_dot`, `waiting_wash` |
| Failed: words, dot, wash | `#B42318`, `#E5484D`, .1 | `#FF938A`, `#FF7478`, .135 | `error`, `error_dot`, `error_wash` |
| Done: dot and segment, wash | `#24BB5E`, .14 | `#45D07B`, .189 | `success_dot`, `success_wash` |
| Skipped, stopped, Send with nothing to send | `#C3CAD2` | `#4D525A` | `primary_disabled` |
| Memory wash | `rgba(121,82,255,.1)` | `rgba(170,145,255,.14)` | `memory_wash` |
| Ink washes | .05, .06, .07 | .075, .088, .101 | `fill_chip`, `fill_hover`, `fill_track` |
| Lines | .08, .1, .14, .16 | .092, .115, .161, .184 | `hairline`, `hairline_card`, `hairline_control`, `hairline_strong` |
| Colours of the mark and of the turning ring | `#F5C451` `#F29B7B` `#8D9CE8` `#5B9BFF` | the same | `AGENT_MARK` |

These are not among the tokens of the whole app. Those of the run card are in `design_tokens::run::Colors`. S3 and S4
add each of the others with the step that first needs it, in both themes.

| Where | Light | Dark | Of the run card |
| --- | --- | --- | --- |
| Tick of a finished step, "Done in 42 s" | `#09441F` | `#A6E6B7` | `tick` |
| Circle behind that tick | green .18 | green .243 | `tick_wash` |
| Segment that is running | `#5B9BFF` | `#82B3FF` | `running` |
| Ring of a card that works, 1.5 px | `#A9B5EE` | the same (the canvas does not change it) | `edge_working` |
| Glow under it, `0 4px 16px` | `rgba(91,111,216,.12)` | `rgba(145,159,241,.168)` | `edge_working` |
| Ring of a card that waits, 1.5 px; its glow | amber .6; .12 | amber .78; .156 | `edge_waiting` |
| Ring of a card that failed, 1.5 px; its glow | red .45; .1 | red .608; .135 | `edge_failed` |
| Circle of a step that waits; that failed | amber .22; red .12 | amber .286; red .162 | `waiting_wash`; `failed_wash` |
| Segment and step to come; count of the reminders | ink .1; .08 | ink .14; .114 | `to_come`; none |
| Line round a chip, a source or an offer; round the field | line .12 | line .138 | `chip_line`; `agent::input_line` |
| A piece of the page the person quoted | `#FFF6D6` | `#3E3519` | none |
| "Saved as a routine" | `#3B1D9E` | `#CBBCFF` | none |
| Tile of a routine | `#E5EFFC` with `#042F97` | `#1F2C3D` with `#B0CCFF` | none |

Amber is `226,164,0` (dark `238,182,63`), red `180,35,24` (dark `255,147,138`), green `36,187,94` (dark `69,208,123`),
ink `21,17,12` (dark `242,237,230`), line `5,54,89` (dark `225,235,245`).

### 5.2 Panel, header and tabs

`design_tokens::agent` (`design-tokens/src/agent.rs`) already holds these sizes, but for the count.

| Part | Measure |
| --- | --- |
| Panel | 8 from the window's right and foot, 400 wide (420 in Full Agent), corners 16. Its top is at 100 with horizontal tabs, 132 with the bookmarks bar, 50 or 82 with vertical tabs, 52 in Full Agent. Shadows `0 0 0 1px` ink .05, `0 1px 2px` black .05, `0 4px 16px` black .05 |
| Header | 52 high, 14 at the left and 8 at the right, gap 10. Mark 28. "Agent" 14/18 semibold; under it 12/16 in the second colour, cut with an ellipsis: "Sees {the tab's title}". Two buttons of 32, corners 9: Full Agent, Close |
| Tabs | 40 high, 8 at the sides, gap 2, a line along the foot. Chat, Memory, Routines, Reminders. Icon 14, gap 5, 6 at the sides, 13/18. On: semibold in ink with a line of 2 under it. Off: medium in the third colour |
| Count on a tab | At least 18 by 18, 11 bold. On Chat what waits for the person, white on the waiting dot's colour. On Reminders what is due today, second colour on ink .08. Memory and Routines have none |
| Flow of the chat | 16 at the top, 14 at the sides, 12 at the foot, 14 between two things |

### 5.3 The chat

| Part | Measure |
| --- | --- |
| Empty chat | "Ask about this tab, or hand me a task." 20/28 semibold, letters −.01em. Under it 13/20 in the second colour: "I can read your open tabs and click and type in pages. When something is your call I ask with cards, and I check with you before anything that sends, buys or changes your things." |
| Suggestion | At least 52 high, 8 by 12 inside, gap 12, corners 12, line .1. Tile 30 with corners 9: pale for a question, ink with a white icon for a task. Name semibold, hint 12/16 under it |
| What the person says | At the right, at most 88% wide, 9 by 14 inside, corners 18, ink .07. A quoted piece of the page over it: 8 by 12, corners 14, a line of 3 at its left in the waiting dot's colour, 13/19 |
| Before the first word | Mark 22, turning; the words 14/22 medium, a light passing over them |
| What the agent says | Mark 22, 1 from the top, gap 10; 14/22; 8 between its parts |
| Source | 26 high, 5 at the left and 10 at the right, gap 6, 12/16 medium, line .12; the site's icon 15 with corners 4 |
| Button under an answer | 32 high, 14 at the sides, 13 medium, white on ink |

### 5.4 The run card

Its sizes are constants of `design_tokens::run`.

| Part | Measure |
| --- | --- |
| Card | 14 inside, gap 12, corners 18, white |
| Ring | At work 1.5 and a glow; waiting and failed the same in their colours; otherwise 1 of the line .1 and `0 1px 2px` black .04 |
| Head | Gap 8. Dot 8: the mark's four colours while it works, else the colour of how it stands. Title semibold on lines of 20, two at most. Status 22 high, 8 at the sides, 12/16 semibold |
| Status colours | At work and done: ink on ink .06. Paused and stopped: second colour on ink .06. Waiting and failed: their words on their washes |
| Bar | Segments 4 high, corners 2, gap 3: done, running, waiting, failed, skipped, to come |
| Steps | 9 between two, gap 10 between mark and words. The mark has 18 by 20 |
| Marks | Done: circle 18 with a tick. At it: ring of the four colours, 14, turning. Waiting: circle 18 with "?", 11 bold. To come: ring 14 of 1.5. Failed: circle 18 with "!". Skipped: circle 18, ink .07, with "–" |
| Words of a step | 14/20: semibold when at it, waiting or failed, else medium; third colour when to come. Under it 13/18 in the second colour |
| What the person answered | "You chose {x}": 22 high, 7 at the left and 9 at the right, gap 5, 12/16 semibold on ink .06 |
| Tab chip | 24 high, 4 at the left and 8 at the right, gap 6, 12/16 medium, line .12 |
| When it is over | The steps are folded. "Show all {n} steps" and "Hide the steps": 26 high, 12 medium, an arrow that turns over |
| Buttons | 30 high, 12 at the sides, 13 medium, line .16, gap 6: Pause, Stop, "Follow on screen" with a small switch, "Watch in Full Agent" |
| Words of the status | "Working · step 3 of 7", "Needs your answer", "Needs your permission", "Waiting for your OK", "Your turn", "Needs your picks", "Stuck on {site}", "You have the tab", "Paused", "Done", "Stopped" |

### 5.5 Cards that wait for the person

| Part | Measure |
| --- | --- |
| Card | Under the steps of its run. 14 inside, gap 12, corners 16, `panel`, line .1 |
| Head | Gap 8. Tile 22 with corners 7 on ink .06, icon 13. Kind 12/16 semibold: "Question", "Permission", "Your turn". At the right "Step 3 of 7" 12/16 in the third colour |
| Question | 16/22 semibold, letters −.005em. The reason 13/19 in the second colour, 4 under it |
| Answer | White, corners 14, 10 inside and 12 at the right, gap 12, 8 between two. Ring 1.5 in ink .7 for the recommended one, 1.5 in ink for the chosen one, else 1 of the line .14. Name 15/20 semibold. "Recommended" 20 high, 11/16 semibold, white on ink. Detail 13/18 in the second colour. Radio 20 at the right, ring 1.5. (The picture at its left, 52 by 58, is left out) |
| The person's own answer | 42 high, corners 12, white, line .14: "Something else…", and a Send of 32 |
| Small button | 30 high, 9 at the left and 12 at the right, gap 6, 13 medium, line .16 |
| Permission | A white box with corners 12, 10 by 12 inside, gap 12, line .12: tile 38 with corners 11, a name in semibold, 12/16 under it. For something private a tag "Value hidden", 22 high, 11/16. Lines of what it may do 13/18, gap 6. Buttons 36 high: the yes in ink with 16 at the sides, the no in the second colour with 12 |

### 5.6 The result, and offers

| Part | Measure |
| --- | --- |
| Result | Under the folded steps. 12 inside, gap 10, corners 14, `panel`, line .1. "Done in 42 s" 12/16 semibold with a tick; the answer 14/21; its sources on white |
| Buttons | 30 high, 13: "Make it a routine" (then "Saved as a routine" on the memory wash), "Run again" |
| Offer to remember | 12 by 14 inside, gap 10, corners 16, line .12. 12/16 semibold over 14/21 medium; buttons 32 high |
| Brief of a routine | 14 inside, gap 10, corners 18, line .12. Rows with a glyph of 24, 13/18 semibold over 13/19 |

### 5.7 The composer

8 at the top, 12 at the sides and the foot, gap 6. A field at least 52 high, corners 28, 16 at the left and 6 on the
other sides, gap 8, `0 0 0 1px` of the line .12 and `0 2px 8px` black .06. The words are 15 and the field 38 high.
Send is 38: ink with something to send, else the colour of a button that is off. Under it, 12/16 with 10 at the sides,
one line: "Sees this tab · asks before changing your things". Placeholders: "Ask about this tab, or give a task", and
while a question is open "Type an answer, or ask something else".

### 5.8 Memory, Routines, Reminders

| Tab | Measure |
| --- | --- |
| Memory | 16, 14, 12 around, gap 16. Title 18/24 semibold, 13/19 under it. Search 38 high, corners 12, ink .05. Groups with a 12/16 semibold title and a count. A row: 9 by 8 inside with 10 at the left, gap 10, corners 12; icon 26 with corners 8; 14/20 medium; "{source} · {when}" 12/16; switch and a button of 26 to forget |
| Keys, in the same tab | "Each key is a tool I can use for you. I never see what’s inside." Rows 8 inside, gap 10, corners 12, line .1; tile 28 with corners 8; a chip 26 high: "Ask each time", "Always allowed", "Off" |
| Routines | 16, 14, 14 around, gap 12. "Missions that run on their own schedule and leave their results in the chat." New, 32 high. A routine: 12 inside, gap 10, corners 16; icon 34 with corners 10; name semibold, when 12/16, a switch; a note 13/19; chips 22 high with the next and the last run; "Run now" 30 high, "Change time", "Delete" in the failed words' colour |
| Its form | 12 inside, corners 16, `panel`. A field 40 high with corners 10: "What should I do?"; chips 30 high for when: "Weekdays 8:00", "Every day 9:00", "Every day 18:00", "Every day 20:00", "Fridays 17:00"; "Create routine" 34 high, "Cancel" |
| Reminders | 16, 14, 14 around, gap 14. "Yours and the ones I set for you." A box to add: 10 inside, gap 8, corners 16, `panel`; a field 40 high "Remind me to…", Add 32 high, chips 28 high: "In an hour", "Tonight 20:00", "Tomorrow 9:00", "Saturday 8:00". Groups Today, Tomorrow, This weekend, Done. A row: 8 inside, gap 10, corners 12; a round check of 20; the words medium, struck out in the third colour when done; when 12/16; a button of 26 to delete |

### 5.9 Motion

| What | How |
| --- | --- |
| A new thing in the chat | From nothing and 8 lower, .41 s, `cubic-bezier(.24,1,.4,1)` |
| The mark while it works | A ring of the four colours, one turn in 3 s |
| The step it is at | A ring of the four colours fading into nothing, 14, one turn in 1 s |
| The dot of a card that works | Grows from 1 to 1.4 and back in 1.4 s |
| Words that wait | A light from the left to the right in 1.6 s: third colour, ink, third colour |
| Switch | 34 by 20 with a knob of 16; small 26 by 16 with a knob of 12; .2 to .22 s |
| An answer under the pointer | Up by 1 |
| With "Reduce motion" on | None of it |

## 6. The app today

### 6.1 How one thing a run tells reaches the screen

```text
harness's thread          window's thread, once a tick (10 ms while busy)

Told ───channel──▶ poll_agent ▶ poll_chat_run ▶ Run::dispatch    answers the run's page requests (frozen)
                                              ▶ hear             everything else
                                                 ▶ record_run_event   Told becomes a Change, kept in the mission's snapshot
                                                 ▶ show_change
                                                     ▶ show_in_panel ▶ Sidebar::show ▶ append ▶ the record
                                                     ▶ cx.notify()   the whole window's view is drawn again
```

- The browser window is one cached part (`window/init.rs:66`, `window/view.rs:72`). A notify draws all of it again:
  tabs, toolbar, bars, and what the chat shows. Between two notifies the part is kept, and only what turns is drawn
  over it by the motion layer (`chrome/rings.rs`, `docs/ui-cpu.md`).
- A run exists twice: as entries of the record (the sidebar) and as a `MissionSnapshot` (Full Agent, through
  `board::card`). **A chat opened again from disk has its record and no snapshot of its past runs**: `restore_chat`
  (`sidebar.rs:359`) begins a new mission. So a card of a past run can be drawn from the record alone.
- The panel shows the chat of the tab in front. A run goes on out of sight in its own tab when the person leaves it,
  and its chat hears it there (`sidebar/conversations.rs`).
- The chat's file is written when the person or the agent has said something (`keep`), not at every line. When Sid is
  closed in the middle of a run, the file ends with the last of those, and has no `Took` for that run.

### 6.2 The files

In `crates/desktop/src/sidebar/`, with their lines. The limit is 500.

| File | Lines | What it does | Still changed by |
| --- | --- | --- | --- |
| `../sidebar.rs` | **498** | The panel's state, `append`, `keep`, `restore_chat`, `box_width` (frozen) | none |
| `files.rs`, `files/{cards,handing,press,says,clipboard}.rs` | 119, 102, 188, 189, 36, 137 | The files of a chat (§7.8): where they are, their cards, how they go with words, what a press on one does, what the cards say, the files on the Mac's clipboard | none |
| `entry.rs` | 145 | `Entry`; what a line that a run told was, `Work` (§7.2); which entries take the chat to its end | none |
| `run_card.rs`, `run_card/lines.rs`, `run_card/says.rs` | 236, 154, 56 | What the panel knows of a run for its card, and what a press on it does; the record as the grouping reads it; the card's words | S3, S5 |
| `crew.rs` | 203 | The parts of a task that are worked on side by side: one entry that goes on in place, what the panel says of a run meanwhile, what a press on their card does (§7.5) | none |
| `timer.rs`, `spent.rs` | 340, 105 | The count of the run that is on, its stages, "Took…"; what the run has cost so far (§7.5) | none |
| `scroll.rs`, `words/follow.rs` | 206, 213 | Where the chat stands as it grows; a selection that goes with its words (§7.5) | none |
| `sent.rs` | 60 | What the buttons send: the two answers of a permission, and the suggestions | none |
| `view.rs` | 190 | The panel, and the flow of the chat | S3 |
| `view/header.rs` | 431 | Mark, name, line, money, buttons. Asks what the key spent while it is drawn, so that must stay in the header | none |
| `view/more.rs` | 371 | What hangs from ⋯: its menu, and the list of earlier chats | none |
| `view/empty.rs`, `parts.rs` | 193, 103 | The empty chat; a line of activity, a suggestion | none |
| `view/entries.rs`, `questions.rs`, `controls.rs` | 192, 64, 60 | One entry of the record; the open questions; the count and the buttons of a task that has no card | S3 |
| `view/spend.rs` | 158 | The money chip | none |
| `view/choice.rs` | 64 | A question with answers, through `agent_home::choice_card` | S3 |
| `view/stage.rs` | 65 | The tests' window, in which a part of the panel is drawn and pressed | none |
| `events.rs` | 306 | `poll_chat_run` (:29, frozen), `hear` (:64), `show_in_panel` (:109), and `Sidebar::show` (:120): what a change leaves in the chat, with no window | none |
| `mission.rs`, `submit.rs`, `agent.rs` | 370, 306, 386 | Frozen | none |
| `tools.rs` | 217 | The tabs Chat, History, Runs, and the history list | S4 |
| `composer.rs`, `composer/row.rs` | 450, 171 | The field with the files over it, what it asks for, and where the menus hang (`Anchors`); the line under it | none |
| `composer/buttons.rs`, `hints.rs`, `menus.rs`, `picker.rs`, `voice.rs` | 80, 63, 374, 445, 379 | Send and Stop, help, the menus over the page, the models, the microphone | none |
| `ask.rs`, `ask/cards.rs`, `ask/cards/offers.rs`, `ask/cards/remembered.rs` | 380, 436, 121, 48 | Questions for a detail, the look of a card that waits, offers, what was remembered | S3 |
| `saved.rs`, `saved/kept.rs` | 258, 215 | Chats on disk, 50 for each profile; what of each entry is kept | none |
| `glance.rs`, `logs.rs`, `copy.rs` | 224, 350, 257 | The lines of HutchPet and of the agent's card in the tab sidebar, `conversation.md`, Copy | none |
| `conversations.rs` | 473 | A chat for each tab: what belongs to a chat is swapped when another comes in front. Before S3 adds its field, its tests move to `conversations/tests.rs` | S3 |
| `words.rs`, `draft.rs`, `selection.rs` | 475, 222, 240 | Selectable words, a draft from a web search, selected text | none |
| `today.rs`, `reminders.rs`, `full_view.rs`, `full_view/telling.rs`, `relay.rs` | 324, 170, 299, 383, 121 | Full Agent's day rail and reminders, its view, what the person says there, the debug relay | read by S4 |
| `tests.rs`, `tests/{sent,record,kept}.rs` | 47, 168, 496, 173 | S0's tests | none: they are not edited |

Outside it: `agent-home/src/run_card.rs` (320) with `run_card/{group,steps,marks,parts,cut,crew}.rs` (386, 115, 160, 332,
115, 312), `cards.rs` (286) and `view/run.rs` (281), `design-tokens/src/agent.rs` (72), `run.rs` (196) and
`full.rs` (32), `app/schedules.rs` (471), `viewport/native_settings/agent/schedules.rs` (484),
`locale/ko/panel.rs` (454).

### 6.3 Everything that reads the record

The card must not change what any of these gives.

| Reader | What it takes | What must stay |
| --- | --- | --- |
| `Sidebar::append` | The entry before | The same line twice in a row is kept once |
| `Sidebar::last_line` | The last line or `Reply` | Why a task could not begin |
| `glance_of` (`glance.rs`) | The last line, `Note` or crew | What HutchPet says the agent does |
| `conversation_text` (`logs.rs`) | Every entry | `conversation.md`, word for word |
| `Entry::copyable` (`copy.rs`) | What has a Copy button | The words that are copied |
| `Entry::kept`, `Kept::entry` (`saved/kept.rs`) | Every entry but the cards and pictures. A crew and files are kept as a line with what they are beside it, so an older build opens the chat and shows the line | Chats on disk, both ways |
| `Sidebar::show`, at `Change::Finished` (`events.rs:218`) | The last entry | An answer that repeats the last line is not added |
| `begin_run` (`submit.rs:177`, frozen) | The last `Reply` | An error is not said twice |
| `chat_cost` (`timer.rs`) | Every `Took` | The money of the chat |
| `ask.rs`, `draft.rs`, `remembered.rs` | Their own entries, some by index | The record is never put in another order |

`Entry::line` gives the words of a line, whoever told it, and `append`, `last_line` and `glance_of` ask it. It and
`copyable` end in a `_` arm: the compiler does not point at them when a kind of entry is added. S0 has a test for each
reader, which holds what it gives.

### 6.4 What is there to build with

- `agent_home::choice_card` and `agent_home::run_card`: cards that are given values and hand back what was pressed.
  `agent-home` depends on no engine, run, key or profile. What stands in the run card and is not its own, a question or
  the result, is drawn by the panel and given to it, as the entries of its record are.
- `agent-home/src/tests.rs` (`Stage`): draws a view in a window that is never shown, finds things by name (`shows`)
  and presses them (`click`).
- `sidebar/view/stage.rs` does the same for a part of the panel. The panel itself needs a window with an engine, so what
  is to be tested is drawn by a function of any view, which hands back what was pressed: the header, the empty chat, the
  composer and the ⋯ menu are.
- `more_menu` and `history_menu` (`view/more.rs`): menus drawn inside the panel, over the flow.
- `begin_agent_run`, `take_over`, `act_on_mission`, `stop_agent`, `show_full_agent`: what the buttons call.
- `open_mission` (`today.rs:143`): how the tab of a run is brought to the front.
- `change_setting_form` (`window/native_settings.rs:137`): sends any form of Settings from anywhere in the window.
  `open_settings_section` (:202) opens a section, such as `sid://settings/memory`.
- `app::schedules`: `state` from memory, `request_run`, `decide`, `stop`, `reminder_done`, `snooze`.
- `design_ui`: `Switch`, `SearchField`, `Field`, `Checkbox`, `Reveal`, `motion::reduced_motion()`.
- `Rings` (`chrome/rings.rs`): a place left in the cached view, at which the motion layer draws an icon that turns.

### 6.5 What GPUI 0.2.2 can draw

It can: straight gradients of two colours, an icon that turns or grows, a line cut with an ellipsis, opacity,
animations. It cannot: words cut after two lines (§11), a gradient round a centre, letters filled with a gradient, a
box that is scaled or moved by a transform. So a ring of four colours is four arcs, and a light over words is a colour
for each letter.

## 7. How it is built

### 7.1 The record stays; the card is a way to draw it

The record keeps its order and its words. `conversation.md`, the debug relay, HutchPet and the saved chats read it as
before. A pure function in `agent-home` groups the entries of a run into a card, and the card's view is there too,
beside `choice_card`. The panel gives it the record, what the snapshot of the run that is on knows (how it stands,
which buttons can be pressed), and the stages of its plan, which the panel keeps itself (§7.4, rule 12).

### 7.2 What each line is

The agent's words and the tool's label become the same `Change::Step`. The window still sees which it was when it
hears the event, so the record keeps it, in an entry of its own: `Entry::Worked { text, kind: Work }`
(`sidebar/entry.rs`).

| Kind | Comes from | On the card |
| --- | --- | --- |
| `Start` | The window's own first lines of a run: "Reading 2 tabs given as reference", "Looking at the current tab" | Says where a run begins; what it does now until the run says something |
| `Said` | `Told::Progress`, but for the three lines below | A step |
| `Did` | `Told::Action` | What it does now, replaced in place |
| `State` | Three lines of `Told::Progress` that are the same in every run | What it does now |
| `Used` | `Change::Resources`; it also keeps the resource's kind, its title and how it went | A chip under the step, one for each resource |

- **It is an entry of its own, not a field of `Entry::Activity`.** `mission.rs:167` and `submit.rs:109` build
  `Activity` from one string, and both are frozen. `Activity` stays for the window's own words (a tab taken over, a
  chat that could not be read, a selection that is read) and for chats saved before.
- **How the kind gets there.** `hear` notes in `Sidebar::telling` what the event was, before it calls `show_change`,
  and clears it after. `Sidebar::show` reads it at `Change::Step`. A `Step` without a note is one `begin_run` told by
  itself: `Start`. `poll_chat_run`, which answers the run, is not edited.
- **The three lines** are "Waiting for the page to load" (`browse/look.rs:362`, `conduct/execution.rs:74`), "Writing a
  reply" (`conduct/mod.rs:235`) and "Drawing the picture" (`conduct/mod.rs:271`). The harness takes its words from the
  app's own table (`sid_harness::words::set`, `app.rs:217`), so comparing with `t("…")` holds in both languages.
- **On disk** `Kept::Activity { text }` has a `kind` with a default, written only when there is one. An older build
  ignores it, and an older chat opens without it. There is no new tag: `Kept` is told apart by its tag, and a build
  that does not know one cannot open the chat at all. The release and a development build may share a profile.
- **The words stay**: a `Used` line still reads "{title} · Opened" in the record. `append` compares the words alone,
  so the record has exactly the lines it had before.
- **What has no kind is known by its words** (`sidebar/run_card/lines.rs`): the window's first lines, the three lines,
  what stands under what was understood, "Stopped.", and "Reading your selection". Each is looked for in both
  languages, because a chat can have been kept while the screens were in the other one.

### 7.3 What the grouping gives

```rust
// agent-home/src/run_card/group.rs
pub enum Line<'a> { Person, Aside, Start, Said, Did, State, Used, Understood, Plain, Reply, Draft, Other, Ended }
pub struct On<'a> { stages: &'a [Stage], waits: bool }     // the run that is on
pub enum Block<'a> {
    Entry(usize),                                          // drawn by itself, as before
    Run(RunCard<'a>),
    Quiet { on, now, lines },                              // no card (rule 4)
}
pub fn blocks<'a>(lines: &[Line<'a>], on: Option<On<'a>>) -> Vec<Block<'a>>

// agent-home/src/run_card.rs
pub fn run_card(card: Card, draw: &Draw, cx, press: impl Fn(&mut V, Press, ..)) -> Div
pub struct Card<'a> { key, run: &'a RunCard, open: Open, live: Option<Live<'a>>, took, dark }
pub struct Live<'a> { stands: Stands, held, site, can_take_over, behind }
pub struct Draw<'a> { words, entry, say }                  // what the panel draws in it
pub enum Open { Folded, Steps(usize), Record(usize) }      // kept by the panel, from this step or line on
pub enum Press { Act(Act), Open(Open) }
```

`blocks` borrows, has no clock and no window, and answers with places in the record, which it never changes. **Each
place is in it once**: a test makes up 20,000 records and finds no entry lost or twice. The card decides what is shown
and which buttons there are; the panel says how the run stands and what a press does.

### 7.4 The rules of the grouping

1. **A run begins** at what the person said when the window's own first lines come right after it (`Start`; in a chat
   saved before, the same words). It ends at the next `Took`. When there is none before the next request or the end of
   the record, Sid was closed in the middle of it: it shows as stopped, and what the window said after the run's last
   line is not of it. With an answer and no `Took` it is older than `Took` is, and its card does not say how it ended.
2. What the person said that no run took is a bubble alone, and what follows it is drawn as before: a request that
   waits for a key, a question about selected words, and a saved script, which can come in the middle of a run too.
3. The request stays its own bubble. The card comes right after it.
4. **A run gets a card** as soon as it told anything but where it is (`Start`, `State`), or waits for the person. Until
   then the panel shows the canvas's "before the first word" row with the last of those lines in it. A request that was
   answered in words alone leaves only the answer, with the time and cost under it.
5. **The title** is the note whose detail has a "Starting at" or "Done when" line, known by the same templates of the
   table (the fixed words stand first in Korean too). It is not simply the first note: of 101 saved requests that got
   one, it came first in 92, and the others began with a web search or a model that did not answer. Where the note only
   says "Understood.", and should the harness ever word it another way, the title is the request's first line.
6. Any other note (a model that failed, a chat made shorter, a page found by a search) counts as `State`.
7. **A step** is a `Said` line that is not the same as the step before it. So is what Sid told the person in the middle
   of a run, which is why it stops for them.
8. `Did` and `State` are what it does now, until the next step. Only the last one is shown; all are in the record.
9. `Used` goes under the step it came after, once for a resource, with how that went last. One that failed says so.
10. What the person says to a run that is on, or answers, is a chip under the step, "You said {x}", cut to one line.
    So the card stays the last thing of the chat while the run is on.
11. **The answer** is what Sid told last, and keeps its own place after the card, as its sources, a card, a picture, a
    file and a draft do, in their order. An answer that the run had said already is not told twice (`Sidebar::show`), so that
    line is it.
12. **A run with a plan** lists its stages in place of its steps, and under the one it is at the last thing it said.
    When it is at none, that stands as a step of its own before those to come. The harness's `Waiting` is to come,
    `Now` is the one it is at (amber while a question is open), `Done` and `Failed` are what they say.
    - **The stages are those told since the run began.** The panel keeps the last `Change::Plan` in the run's
      `TaskTimer`, which begins empty with each run and goes with its chat from tab to tab.
    - They are not taken from the snapshot. It keeps the plan of the run before (`begin` in
      `sid-harness/src/mission/reduce.rs` does not clear it, and a plan is told only when there is one), so a run
      without a plan would show the stages of another.
    - When the run ends, `took` puts them on its `Took` entry, in a field with a default, so that the card is the same
      tomorrow.
13. **A chat saved before** has no kinds: its card has the title, how it ended and its time, and "Show the record".
14. A tick on a step means that the agent went on from it, not that Sid checked it. The last step, or the stage the
    run was at, has the tick in a run that is done, "!" in one that failed and "–" in one that was stopped.

### 7.5 What the card shows

| How it stands | Ring and dot | Status | Body | Buttons |
| --- | --- | --- | --- | --- |
| At work | Blue ring, dot of four colours | "Working"; with a plan "Working · step 2 of 3" | The last 3 steps, the one it is at, what it does now, site chip | Take over, Stop, Show its tab, Watch in Full Agent |
| Held up by a slow model | The same | The same | What it does now is `sidebar.status`, in the waiting colour | The same |
| An answer is needed | Amber | "Needs your answer" | The same; the question's card is at the end of the chat until S3 | Stop, Show its tab; Take over while the run can go on without the answer |
| Leave is needed | Amber | "Needs your permission" | The same | The same |
| The person's hand is needed on the page, for a value they enter there too | Amber | "Your turn" | The same; what the run asks for is its last step | Continue, Stop, Show its tab |
| The person has the tab | Plain ring, grey dot | "You have the tab" | The steps | Give back to Sid, Stop, Show its tab |
| Done | Plain ring, green dot | "Done" | Folded: "Show all {n} steps" | Run again (S3), Make it a routine (S4) |
| Stopped | Plain ring, grey dot | "Stopped" | Folded | Run again (S3) |
| Failed | Red | "Couldn’t finish" | Folded; the reason is the answer under it | Run again (S3) |

- "Show its tab" is there while the run's tab is not in front. Both panes of a split are in front.
- **One part is open at a time**, the steps or in their place the record: every line as the list had it. A run at work
  that is folded has "{n} earlier steps" over its last ones. Each opens 50 more at a press. What is open begins at the
  same step or line until the next press, so that nothing moves over what the person reads while the run goes on.
- What is open is kept by the panel for each run by the place of its request, not on disk. It belongs to the chat, so
  it is swapped with it (`conversations.rs`) and emptied with a new or a restored one.
- **The foot of the card is the time and the cost**, also while the run is on, whatever it waits for and whatever part
  is open: what it has come to so far, "0:42 · $0.04", and once it is over what it took. The owner asked for it on
  2026-12-22. The same figures stand in the header's line, on the agent's card at the foot of the tab sidebar and on the
  card of a mission in Full Agent. Their digits have one width, so that nothing beside them shifts.
- **What a run has cost so far** is read from the count the harness keeps in the run's folder (`runs/<run>/spent.json`),
  once a second (`spent.rs`). Every call of a model is in it as it answers: those that read the request, plan and write
  the answer, and those of the parts of a task that are worked on side by side. A run that was stopped tells no cost, so
  its card keeps what it had come to by then.
- **Parts of the task that are worked on side by side have a card of their own** (`Entry::Crew`, drawn by
  `agent_home::run_card::crew_card` in the panel and in Full Agent), right under the card of their run: how many are done,
  a bar with a segment for each way they stand, and a row for each part with its mark, its title and what it does or how
  it ended. A row is changed in place, so the chat does not grow. Of a long list five rows show: what the person has to
  do something for, then what is worked on; the rest opens at a press.
    - A press on a row shows the part's page: its own tab, else a tab that is on that page, else the page in a new one.
      Each run counts its crews anew, so only the last crew of a number has tabs.
    - A part that needs the person's hand turns the card amber and puts "Continue" at its foot, and the header, the chip
      in the address and HutchPet say that the person is needed, while the other parts go on. Once nothing goes on
      without them, the run's own card asks, and the button is there alone.
    - How far the parts are is told as the run's status. It holds nothing up, so the panel does not show it as that
      (`Sidebar::held`), and the header keeps the time and the cost.
- **A bar at the chat's right edge** (`scroll.rs`) says where in it the person is, and is dragged. Nothing in the panel
  moves the window: a drag selects words, also from the empty places beside them.
- **A picture opens large** (`window/picture.rs`, `agent_home::picture`) over the window, from its card, the message box
  or the record: the wheel zooms about the pointer, a drag moves it, Escape or a press beside it closes it.
- **The chat stays where the person reads** (`scroll.rs`). At its end it stays at its end. What the person said, is
  told or is asked takes it there; a line of a run's work does not, and a part that is opened is read from its start.
- **A selection goes with its words** (`words/follow.rs`): blocks of words are known by their number, and the card
  changes how many there are over them.
- "Select All" takes what is on the screen. The whole record is in "Show the record" and in the logs.
- The line of the header: "Needs your input", what holds the run up, or "Working · 0:42 · $0.04". Beside the money there
  is not always room for all of that, and then "Working" is what is left out.
- Nothing on the card moves until S5.

### 7.6 What it costs the window's thread

Each thing a run tells draws the whole window again. Before S1 that was with every line of the chat: 25 rows at the
median, 158 at the ninetieth percentile, 482 at most in the saved chats. Grouped, the same chats are 3 things one under
the other at the median, 6 at the ninetieth percentile and 13 at most.

- A run at work shows about 10 rows whatever its length, and one that is over its title, a line to open it, its time
  and its answer. A test draws a run of 2,000 entries and counts what is made for the screen.
- The grouping walks the record once for each drawing and copies no words.
- Everything that moves is drawn by the motion layer, 30 times a second, over a window that is kept (S5).
- Between two things a run tells, the window is drawn once a second for the count, as before. With it the panel looks
  whether the run has kept another step and reads it: 2 KB at the median, 129 KB at most. The steps of 114 runs were
  read in a tenth of a second.

### 7.7 Where the code goes

What is there stands in §6.2. To come:

| New file | What it holds | Step |
| --- | --- | --- |
| `sidebar/view/result.rs` | The result and its two buttons | S3 |
| `sidebar/tools/{history,memory,routines,reminders}.rs` | One file for each list | S4 |
| `chrome/rings/kinds.rs` | What moves besides an icon that turns | S5 |

### 7.8 Files

Both views show files alike: the cards and the files over a field are `agent_home::files`, and what they say comes from
`sidebar/files/says.rs`.

- **They go in** by the clip under the field (the system's own window), dropped anywhere on the panel, or pasted: files
  copied in Finder and pictures. Pasted words go into the field, also when a picture comes with them. Beside the panel a
  dropped file opens in a tab, as before. Any kind and size is taken; a folder, and a file that is gone or cannot be
  read, is named under the cards with the reason.
- **They wait over the words** as small cards until the message is sent or the person takes them back. Files can be sent
  alone; they are then said by their names, which are not drawn under their cards.
- **A message goes with all of its files or not at all.** The chat's folder gets copies, made off the window's thread, and
  only then are the words said (`files/handing.rs`). What stopped it, a file that went meanwhile, a full disk, a run that
  was stopped, puts files and words back where they were and leaves nothing in the chat. The person may go to another tab
  in the meantime.
- **They stay with the chat**: `Change::Given` comes right before the person's words, so it stands before them in the
  record, before the run and outside its card. The files lie in a folder beside the chat's own file, come back with it
  and are deleted with it. A private window has them in a folder that goes when it closes.
- **A file a run made** is one entry, however often the run writes it anew, at the place where it came first. It stands
  after the run's card and stays when that is folded. A later run that changes it shows it again.
- **A press opens it** in a tab beside the chat when a browser shows it by itself, else in the program the person has for
  it. An archive, whatever could run, and what Sid does not know is only shown in its folder. A page a run made opens as a
  file of its own, which can read no other file and nothing of Sid's. A copy goes to the person's downloads and never
  takes the place of a file that is there.
- **On disk** an entry of files is an `activity` line with their names, and the files beside it in a field that an older
  build does not read. Where they are is looked up anew when the chat is opened, by their names within its folder: a file
  that is gone has a card that says so.

## 8. The steps

- In this order. S1 stands on S0, S3 and S5 on S1, S4 on S2 and S3. S6 is last.
- A step is one or a few commits, each with its version. It is taken back by reverting them, together with the later
  steps that stand on it.
- After each step: build, unit tests, the check of the frozen files (§9). Then the owner looks at it in the app,
  before the next one begins.

### S0. Guards, nothing to see (built)

What goes from the panel to the agent is pinned by tests, and the files that stood at their limit have room. The later
steps build on these:

- **What a button sends stands in `sidebar/sent.rs`**: the two answers of a permission (the words, and whether they
  allow) and the suggestions. A view takes them from there, so a button that is drawn another way sends the same.
- **The record is made without a window.** `Sidebar::new` takes the app alone, and `Sidebar::show` is all that a change
  leaves in the chat; `show_in_panel` only has the window watch the field of a new question. A test tells the panel what
  a run tells, through the harness's own types, and reads what it made of it.
- **The words that can be selected are counted in the order they are drawn** (`words.begin()` at the start of
  `content`), so a piece that is moved or grouped asks for its words at its place in the order.
- `packaging/agent_runs.py` prints how long the looks and the actions of the runs took, which §9 compares.

| Tests | What they pin |
| --- | --- |
| `sidebar/tests/sent.rs` | The answers of a permission in both languages and whether they allow, for a task and for one call of a connected tool; an answer that is picked, letter for letter; a detail as it was typed, private or not; the suggestions, in a private window without the one about the history |
| `sidebar/tests/record.rs` | The lines that a made-up run leaves, with what it asks, what it is told and how it ends; `conversation.md` with one entry of every kind; the same line twice in a row; an answer that the chat already ends with; `last_line`; `copyable`; that nothing of the record gets into the thread |
| `sidebar/tests/kept.rs` | A chat on disk opens with every line and is written as it was, an old one too; a chat that is taken up again hands on the same thread |
| `sidebar/glance.rs` | HutchPet's line |
| `sidebar/tests.rs` | The panel's width |
| `agent-home/src/tests/asks.rs` | An answer pressed on the card both views draw goes letter for letter |

They need no change for what the later steps add, a kind of entry and fields in the chat's file: a run that ended is
made from the JSON of such a file, and no test lists every kind.

### S1. The run card (built)

One card for a run in place of its lines, as §7 has it. The later steps build on these:

- **What the card holds left the flow**: the count (`live_row`), the `Took` row, and the buttons Continue, Give back and
  Take over. `view/controls.rs` still draws them for a task that has no card, a question about selected words.
- **The card asks the panel for its words in the order they stand** (`Draw::words`), so that they are selected with the
  rest of the chat. The panel wraps it in `keeps_press()`, so that a press on it does not move the window.
- **Its buttons call what the panel had** (`press_run` in `sidebar/run_card.rs`): `take_over`, `Intent::GiveBack`,
  `Intent::Continue`, `stop_agent(t("Stopped."))`, `activate_search_result`, `show_full_agent`.
- A question still stands at the end of the chat, until S3.

| Tests | What they pin |
| --- | --- |
| `agent-home/src/run_card/group/tests.rs`, `group/tests/ends.rs` | The rules of §7.4 on made-up records, and that no entry is lost or drawn twice |
| `agent-home/src/run_card/tests.rs`, `tests/folds.rs` | The card drawn in a window: how it stands, its marks, its places as the canvas has them, each button and its own press, what is folded, a run of 2,000 entries |
| `sidebar/entry/tests.rs` | The kind of each event in both languages; the stages of a run's own plan; both on disk, read by this build and as a build from before S1 reads them |
| `sidebar/run_card/tests.rs`, `run_card/lines.rs` | What the record makes of a run, one kept before kinds too; how a run stands; every sentence of the card in both languages; what is open goes with its chat |
| `sidebar/timer/tests.rs`, `sidebar/spent.rs` | What a run has come to so far, in a chat out of sight too; what one that was stopped leaves; a count that is half written |
| `sidebar/scroll.rs`, `sidebar/words/follow.rs` | Where the chat stands as it grows; where a selection goes |

### S2. Header, ⋯ menu, empty chat, composer (built)

These have the measures of §5, and what the canvas has no place for stands behind ⋯ and in the line under the field. The
later steps build on these:

- **⋯** (`view/more.rs`) is drawn inside the panel, so it covers no page: New chat and Earlier chats while no run is on,
  then History, Runs and Download logs. It holds the same in a private window. New chat and an earlier chat bring the
  tab Chat to the front. The list of earlier chats stands where the menu was, and goes with a press beside it, on ⋯, or
  with Escape. History and Runs keep their tabs besides, until S4 needs the row.
- **The empty chat** has the canvas's title and under it the app's own "Watch Sid work on the page and stop it
  anytime.": the canvas says there that Sid always checks before it sends, which is not so in Auto. A suggestion keeps
  its words, because they become the request, and has no second line. "Fill in this form…" alone has the tile of a task.
- **The field** grows to eight lines, and a press beside its words is one on it. Send is a rounded rectangle of 38.
  While a run is on and nothing is written, Stop is in its place. With words written Send is there and Stop is on the
  card; a run that has no card yet has both beside the field. The second press of a double press on Send does not stop
  the run that the first began.
- **What the field asks for** is said where it is drawn, and is never sent: "Ask about this tab, or give a task"; while
  a run is on "Tell Sid something while it works"; "Type an answer, or ask something else" while words would answer a
  question. By the harness's rule (`mission/intend.rs`) that is while the first open question is one for an answer: a
  detail has a field of its own, and leave is given with a button.
- **The line under the field** (`composer/row.rs`) says at the left what the chosen way of taking part does, and opens
  its menu. At the right are the clip for files (§7.8), how it sees the page, the model and the microphone. The sentences
  leave no room for a symbol before them: the longest is 239 px wide in the app's font, of the 242 there are. The long
  explanations (`ASKS`, `DECIDES`, `READS`, `CHECKS`) are the line's help, and the model's name is the help of its
  button, which has the amber sign when the model does not read images. The way and the model are held while a run is
  on. What the microphone does has a line of its own over this one.

  | Way | The line |
  | --- | --- |
  | Ask first | "Asks before it agrees, submits or signs up" |
  | Auto | "Decides by itself, within what you write" |
  | Read only | "Reads and searches. Never clicks or types" |
  | Step by step | "Checks with you before each important step" |

- **The menus over the page hang where `Anchors` was marked.** A button that is drawn without its mark opens its menu at
  the wrong place.

| Tests | What they pin |
| --- | --- |
| `sidebar/view/header.rs`, `view/empty.rs` | The measures of §5; that a long title, and the time and cost of a run, leave the money and the buttons where they are; each button and row, and its own press |
| `sidebar/view/more.rs` | What ⋯ holds with a run and without one; what each row does |
| `sidebar/composer/tests.rs` | The measures of the field and its line; the line of each way; Send and Stop by state; what the field asks for by state; that each menu has its mark |

### S3. Cards that wait for the person, and the result

**Changes**: `view/questions.rs`, `view/choice.rs`, `view/entries.rs`, `ask.rs`, `ask/cards.rs`, `ask/cards/*.rs`,
`agent-home/src/cards.rs`, `run_card.rs`. **New**: `view/result.rs`.

**Work**

1. An open question stands in the card of its run, under the steps, and no longer at the end of the chat.
2. **Shown and sent are two things.** What is sent comes from S0's functions. The words on a button are the same words
   today and stay so.
3. **Permission**: the question whole, the reason under it, and a box that names what is asked for.

   | The question has | The box says |
   | --- | --- |
   | `allows` | "Send or submit", "Pay", "Post", "Delete", "Create an account", "Agree, certify or sign", and the site |
   | `vault` | The name of the detail, and "Value hidden" |
   | `tool` | The connected tool, as the question names it |

   A question for leave holds no address (`Question::page` is only for a detail). The site is the one the run's tab
   was on when the question came, noted then and kept with its chat, because a run can go on while a question is open.
4. **Answers to pick**: `choice_card` gets the rows of §5.5, without pictures, prices and facts. The recommended one
   stays first. Full Agent draws the same card, so it changes there too.
5. **The other cards** (a detail, a private detail, a yes or no, what was remembered) get the same frame. "Remembered"
   keeps its Undo.
6. **The result** stands in the card, under the folded steps: the answer whole, its sources, the time and cost. A
   request answered in words alone keeps its answer as a plain message.
7. **Run again** sends the same request as `start_waiting_task` does: to the chat of the tab in front, through
   `begin_agent_run`. It is not shown while a run is on, nor for a run that read tabs given as reference, because
   those would not go with it.
8. Copy shows under a message while the pointer is on it.

**Tests**: S0's, unchanged; what each card sends, and that a press sends it once; the site is the one noted when the
question came; the recommended answer is first; Run again is hidden in the two cases above;
`agent-home/src/tests/asks.rs` with nothing changed.

**Done when** every question of a run can be answered in its card, and what the run hears is what it heard before.

**Risk**: a field in a card that takes the keyboard blurs the page. It takes it on a press only.

### S4. The four tabs: Memory, Routines, Reminders

**Changes**: `tools.rs`, `view/result.rs`, `viewport/native_settings/days.rs` (`describe` becomes `pub(crate)`).
**New**: `sidebar/tools/{history,memory,routines,reminders}.rs`.

**First**: a test that a form can be sent with a web page in front (`change_setting_form`), while a run is on too. So
far only Settings sends one. By the code it can: the window publishes its own state, changes it and takes it back, and
web preferences that are the same as those in force are not applied again
(`engine-cef/src/runtime/preferences.rs:51`), so a run's pages stay as they are.

**Work**

1. **The row**: Chat, Memory, Routines, Reminders. History and Runs are in ⋯ since S2 and show their lists under a row
   "‹ Chat". `is_runs_open` keeps its meaning (`window/runs/parallel.rs` asks it once a second). A private window
   keeps no vault and no schedules, so it has Chat alone and no row. The icons are there:
   `tab-chat`, `brain`, `repeat`, `bell`.
2. **Memory**, to read: `sid_harness::memories::load`, in three groups, Instructions, Preferences, Facts. A row has
   its words, where it comes from ("Kept by Sid", "Written by you", "From your earlier vault") and the day, its site,
   and how often it was used. Search works on the list. Under it the keys (`sid_harness::keys::load`): name, kind,
   sites and when each asks; the file holds no value. Both files are read when the tab is opened and when a memory was
   kept or taken back, **not at each drawing**. "Change in Settings" opens `sid://settings/memory` or
   `sid://settings/keys`.
3. **Routines** are the profile's scheduled tasks, with `app::schedules::state`:

   | In a row | From |
   | --- | --- |
   | Name, when | The task; `describe` |
   | Switch | `schedule-pause` with `<id>:pause` or `<id>:resume` |
   | Next run | `Repeat::next_after` |
   | Last run and how it ended | `ScheduleState::history` |
   | Run now, Stop | `request_run`, `stop` |
   | Delete, on a second press | `schedule-delete` |
   | Change | Settings, where the whole form is |

   Over the list stands what waits for a yes (`ScheduleState::pending`): what, on which page, "Allow once" and "Skip"
   (`decide`). Under it, only when there are some, the routines the person recorded, with Replay (`replay_routine`).
4. **New routine**: what to do, on which site (the front tab's, as a task must name one to ten), and when. The
   canvas's five chips are `weekdays 08:00`, `daily 09:00`, `daily 18:00`, `daily 20:00` and `weekly` on Friday
   `17:00`. Sent as `schedule-save`. The form says in one line what differs from a run in the chat: a scheduled one
   opens pages and follows links by itself, and what clicks a button, types or sends waits for a yes.
5. **Make it a routine**, on a result: opens that form with the request and the site of the run's tab in it.
6. **Reminders** are the schedules of the kind `reminder`. Those that came stand first, with Done (`reminder_done`),
   "In an hour" and "Tomorrow" (`snooze`). Then Today, Tomorrow, Later, and Done for those of one time that are over.
   Add sends `schedule-save` with `kind` `reminder`, `repeat` `once`, a date and a time worked out from the chip. The
   count on the tab is what is due today.

**Tests**: the fields each chip sends make a task that `browser_core::build_schedule` takes; a state made up for the
test gives the rows; the row of tabs in a private window; the files are read once for an opening; Delete needs two
presses; a form that is refused says why.

**Done when** everything in the three tabs does what the same thing does in Settings.

**Risk**: two places to change the same schedules. Both send the same form, so there is one rule for what is valid.

### S5. Motion

**Changes**: `chrome/rings.rs`, `run_card.rs`, `view/entries.rs`. **New**: `chrome/rings/kinds.rs`.
A quarter of a ring is there already, the icon `loading-arc`. The marks of the card are drawn in
`agent-home/src/run_card/marks.rs`, which knows no motion layer: what moves there is given to it by the panel, as its
words are (`Draw`).

**Work**

1. `Place` says what moves there: an icon that turns (as now), an arc with its own first angle, a dot that grows,
   words with a light over them, a veil.
2. The ring of the step it is at: four quarters in the mark's colours, turned together, 14, in 1 s. The mark: the same
   round it, in 3 s.
3. The dot of a card that works: 1 to 1.4 and back in 1.4 s.
4. Words with a light: the view draws them without colour, for their room; the layer draws them with a colour for each
   letter.
5. A new card: a veil in the panel's colour over it, gone in .41 s. It does not rise 8.
6. With "Reduce motion" on there is no place at all: the ring and the dot stand still, the words have the second
   colour.

**Tests**: the places a card at work leaves; none for one that is over, for another tool or a closed panel; none with
"Reduce motion"; and that the layer's drawing does not draw the window's view again (as `chrome/rings/tests.rs` has it
for the ring of a loading tab).

**Done when** those pass, and the look and action times of the runs after it are not slower (§9).

**Risk**: this is the only step that adds work to the window's thread: while a run works, a small layer is drawn 30
times a second, where today only the count is drawn, once a second. `docs/ui-cpu.md` puts such a layer at under 0.5%
of a core, by estimate. It is measured here.

### S6. Pixel pass

Each state of §7.5, and each tab, looked at in:

- light and dark, English and Korean;
- a long title (185 characters), a long step (659), an answer of several screens with a table and code, a long site
  name;
- the panel at 400, at 380 (a window of 700) and at 260 (a window of 400), at the left and at the right of the page;
- horizontal and vertical tabs, with and without the bookmarks bar;
- a private window and a Tor window, where the panel has them;
- Full Agent, whose answer card changed with S3.

The owner's pictures are laid beside the canvas at the same size. What is off is put right in `design-tokens`, not in
a view.

**Done when** the owner says so.

### 8.8 New words of the screen

Every word goes through `t` or `phrase` and has its Korean, which a test asks for (`every_text_has_its_korean`). The
Korean here is a first draft for the owner. A text that has its Korean already keeps it: "Done" is 완료됨, "Stopped" 중지됨,
"Memory" 메모리, "Used {} times" {}번 사용됨; so do "Run now", "Allow once", "Skip" and "Kept by Sid". Those of S1 are in
`locale/ko/run_card.rs` and those of S2 in `locale/ko/panel.rs`, for the owner to look at too.

| English | Korean | Step |
| --- | --- | --- |
| Something else… | 다른 답… | S3 |
| Value hidden | 값 숨김 | S3 |
| Run again | 다시 실행 | S3 |
| Routines / Reminders | 루틴 / 리마인더 | S4 |
| Change in Settings | 설정에서 바꾸기 | S4 |
| Make it a routine / Saved as a routine | 루틴으로 만들기 / 루틴으로 저장됨 | S4 |
| What should I do? | 무엇을 할까요? | S4 |
| Create routine | 루틴 만들기 | S4 |
| Remind me to… | 알려 줄 일… | S4 |
| In an hour / Tonight 20:00 | 1시간 뒤 / 오늘 밤 20:00 | S4 |

## 9. How "no effect on the agent" is shown

1. **Nothing changed where the agent lives.** 61a90d7a is the commit before S0. For the commits of this plan, both
   print nothing. The second one watches the function that answers the run, in a file that is edited.

   ```bash
   git diff --stat 61a90d7a -- crates/desktop/src/sidebar/agent.rs crates/desktop/src/sidebar/agent crates/desktop/src/sidebar/submit.rs crates/desktop/src/sidebar/mission.rs crates/desktop/src/agent_settings crates/desktop/src/agent_settings.rs crates/engine-cef crates/browser-core
   ```

   ```bash
   git log --oneline -L '/fn poll_chat_run/,/^    }/:crates/desktop/src/sidebar/events.rs' 61a90d7a..HEAD
   ```

   Other work goes on in the same branch, so what they print is looked at by its commit. `sid-harness` gets no commit
   from this plan.
2. **The same goes in.** S0's tests were written before the first redraw and are not edited after it. A step that needs
   one of them changed is wrong.
3. **It is not slower.** A look and an action are the parts of a run that the window's thread answers, and no model
   time is in them. The runs since 2026-12-19:

   | | Median | Ninetieth percentile | Count |
   | --- | --- | --- | --- |
   | A look at the page | 393 ms | 559 ms | 968 |
   | A batch of actions | 591 ms | 2,429 ms | 725 |

   After S1 and after S5 the same is printed for the runs of the new build. A median or a ninetieth percentile that is
   more than 10% higher is looked into, with the pairs below, before the next step. Sites differ, so runs are compared
   on one site.

   The first run with the card, on 2026-12-22, was on a site that 13 runs since 2026-12-19 had been on. A look took it
   478 ms at the median and 509 ms at the ninetieth percentile, against 463 and 530 ms in those; a batch of actions 720
   and 1,598 ms, against 813 and 2,647 ms. That is not slower, as far as one run can say.
4. **The same runs, before and after.** Sites and models differ from run to run, so only pairs can be compared: the
   same three requests, three times each, on the build before S1 and on the builds after S1 and after S5, through the
   debug relay (`docs/debug-relay.md`), all on **one commit of the harness**. The requests are made up for it: read
   and answer, search and compare, fill in a form with placeholder details and stop before sending. The builds take
   turns, because what Sid remembers of one run can help the next. Compared are how the run ended, its steps, its look
   and action times, and its time without the model's.

   That is 27 runs, about $3 at the median cost of the runs since 2026-12-19 ($0.10). It needs the owner's yes each
   time.

A step is taken back when it makes a look or an action slower in the pairs, when it needs a frozen file or one of S0's
tests changed, or when a run hears or is asked anything it was not before.

## 10. What will still look different

- The steps are the agent's own sentences, longer and less even than the canvas's, and so is the title. A slow site
  takes its time.
- Most runs have no plan, so most cards have steps and no progress bar.
- Under a step there is what the agent does, not what came of it.
- Answers to pick have no pictures, prices or facts, and a suggestion has no second line.
- The header has the money and ⋯ besides the canvas's two buttons, and the line under the field four small ones.
- GPUI cannot shrink a button while it is pressed. A new card fades in without rising. The turning ring has four
  colours side by side, not one flowing into the next.

## 11. For whoever builds it

- **The frozen files stay as they are.** When something seems to need one of them, or `sid-harness`, stop and ask the
  owner.
- `AGENTS.md` holds: code files of at most 500 lines, a split that changes nothing else, and a new version in every
  commit that changes the product.
- **This repository is public.** No request, site, name or address from anybody's runs goes into code, tests,
  documents or commits. What a test needs is made up.
- Checking is the build and the unit tests. The owner looks at the app. A run through the debug relay costs model
  money and needs a yes.
- Screens are drawn in GPUI. Colours and sizes come from `design-tokens`.
- Things that went wrong before:
  - The window's view is kept between two notifies. A change without `cx.notify()` does not show, and a notify from
    inside a drawing asks for no frame (`docs/ui-cpu.md`).
  - `design_tokens::shadow` is given the canvas's blur and halves it. A blur given to GPUI directly is twice as wide.
  - What is drawn with `deferred` begins without a text style: give it its size and line.
  - `line_clamp` does not cut words after two lines. With an ellipsis too, GPUI cuts them to one line; without it the
    last line stops in the middle of a letter; and it keeps the lines it made of a text without how many they were cut
    to, so that words once cut stay cut when they are to be whole. `agent-home/src/run_card/cut.rs` cuts them.
  - In a test's window every letter is as wide as every other, so a test cannot say where real words break.
  - A card keeps its press with `keeps_press()`. Stopping the event does not keep the window from moving.
- After each step, correct here what turned out to be different, and cut what is built down to what was decided. No
  list of commits and no record of a build goes into this file. A comment in the code names this file, not a section
  of it.

## 12. Open, and not verified

What the owner may want otherwise, and what the plan does as long as nothing else is said:

| Question | The plan does |
| --- | --- |
| "Routines" is two things: the canvas's missions on a schedule, and the app's "Recorded routines" | The tab lists the scheduled tasks, and the recorded ones in a group under them |
| A tick stands on a step that nobody checked | The canvas's green tick, meaning that the agent went on from there. A grey one would say less |
| Memory can be read in the panel, not changed | Settings is one press away. Changing it there and here would be two places for what every run is told |
| The model's name is behind a small button | The canvas has one sentence under the field. The name would take half of it |
| The card with answers is drawn by both views | It changes in Full Agent too |
| A list of steps for every task (B) and richer answers (C) | Not planned. Each would be a change of the agent |

Not verified:

- The owner has used the card in the app, with the header and the empty chat of S2. The field with its line, and the
  time and cost while a run is on, were not seen there yet. Of S3 to S6 nothing was built: what is written of them is a
  design, and that of S5 most of all.
- Files were not handed over or opened in the app yet: what the system's own window for choosing files, a drop from
  Finder and Finder's "Show" do there is for a person to try. The tests stand in for the first and the last, and GPUI
  lets no test drop a file that has a path.
- That a form of Settings can be sent with a web page in front, and leaves a run alone, is read from the code and was
  not tried. S4 begins with that.
- How much of a title two lines hold beside the status. By estimate about 60 characters, where the median is 98.
- The numbers are of one Mac and one person's runs.

Seen on the way, and not part of this plan: Full Agent's card takes the stages from the snapshot (`mission/board.rs`),
so by the code a run without a plan shows there those of the run before it in the same chat (§7.4, rule 12). Mending
it is a change of `sid-harness` and waits for the owner's yes.
