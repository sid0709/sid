# Diary, Memory Vault and Key Vault

**Status (2026-12-17):** agreed, and built (§7.1). The owner said yes to the plan with every recommendation of §8
("추천안대로 진행"), and asked while it was built for the harness to own the parts' decisions (§3).

The owner said Sid's agent has the wrong idea of its diary and its Memory Vault, and asked for a third part, a Key
Vault. This page sets their model beside what Sid does today, and plans the three parts on the harness-first rule
(`agent-core.md`): what is decided, written, asked and kept is `sid-harness`'s; the app keeps values where the system
keeps secrets, draws the pages and sends intents.

## 1. The owner's model

1. **Diary**: a daily summary of the owner's own orders to the agent, and only their orders. A record of what they
   asked for.
2. **Memory Vault**: a database. A memory is like a system instruction or a preference.
3. Both are kept **automatically**: the AI decides whether something becomes a memory, and how it is kept (its kind,
   its form).
4. **Key Vault**: apart from both. A key → value store, like Redis, for sensitive values. Each entry the owner makes
   becomes a tool of its own. The agent calls the key to do the work (to pay with a card) and never reads the value
   (the card number).

This makes sense, and it is how current agents keep these apart: a log of what the person asked; standing
instructions and preferences that a model writes and updates by itself (ChatGPT's and Claude's memory, Mem0's add,
update and delete); and secrets used by reference at the moment of use and never shown to the model (browser-use's
`sensitive_data` placeholders, limited to sites; 1Password's agentic autofill, which fills the browser after the person
approves; MCP servers that hold their own tokens). Three things make the Key Vault hold up:

- **Each key says where it may be used, and when to ask.** A tool that types a card number wherever the model asks is a
  tool a page can talk the model into using. A key carries its sites (for an API token, its hosts) and its asking rule.
  A call outside its sites is refused before anyone is asked.
- **"Never reads the value" covers what comes back.** A card number typed into a plain field is in the next screenshot,
  and in the page's text written another way (`4242 4242 …`). Today Sid takes a typed value out of the page's text by
  exact match only, and leaves pictures alone. The Key Vault also matches the value's other spellings, and paints over
  it in the pictures.
- **A key may hold several parts**, as a Redis hash does: a card is its number, expiry, CVC and the name on it. One
  entry, one tool; the call names the part.

## 2. Today, and where it differs

| | Today | The owner's model |
|---|---|---|
| Diary | A log of runs: day, time, Completed, Failed or Stopped, seconds, panel or Full Agent (`browser-core` `DiaryEntry`, written by `desktop/src/window/diary.rs` when a run ends, the last 200 in `profile.json`; Settings > Diary). No word of the owner's, no summary, no model. | The owner's orders in their words, and a summary of each day. |
| Memory Vault | A tree of notes and files (`crates/memory-vault`: `vault.json` version 2 and `vault-files/`). The owner writes the notes and imports the files in Settings; a model writes one memo for each file (Analyze). An answer to a run's question for a detail is kept under `Answers/` (the card's *Save to vault*), a yes or no as an answer, and answers the run typed are offered on a Keep card and kept on the owner's Save: nothing is kept without the owner (the harness's `learned/learn.rs`). Every open note goes into the run's system prompt whole, as "Details of the person … use them for the page's questions" (the harness's `person/vault.rs`). | Memories, which are instructions and preferences, in a database, written and updated by the AI by itself. |
| Secrets | Private notes inside the Memory Vault: the words in the Keychain (`org.sid.browser.vault`), the note in `vault.json` without them. When a run starts the app copies every private note's value into the run (`desktop/src/vault/run.rs`, `Kit::of`). The model is told the key and the label and types one with `"vault": key` (the harness's `browse/tab/handed.rs`); the owner is asked once a run before each is typed; there is no limit to sites. The values are taken out of the page's text and the actions' results by exact match (the harness's `person/secrets.rs`); screenshots stay as they are. Settings > Passwords keeps passwords, cards and addresses for the owner's own autofill: the agent does not use them on the Mac. | A Key Vault of its own: key → value, a tool for each entry, the value used where it is needed and never seen. |

What stays: a page never writes to memory (`learn.rs`); private windows, Tor windows and guests keep nothing; a value
the model must not see is in no prompt, history, trace or summary, by construction.

## 3. Where the parts live

The owner's rule, said again on 2026-12-17 while this was built: finding what is worth keeping, picking it out of a
store and using it while the AI reasons is the harness's. The app hands the harness where things are kept (the
profile's folder), the means (its model clients, its credential store) and what happened (an intent, a run's end, a
page opened), and draws what comes back. Each part's decisions, files, prompts, models and threads are the harness's.

| Part | `sid-harness` | The app (the Mac first, then the iPhone) |
|---|---|---|
| Diary | `person/diary`: the order, the day, the file (`diary.json` in the profile's folder, under the `kept` lock), redaction, which days are due, the summary's prompt and its reading. `mission::intend` says which intents are orders (`Effects::order`). `mission::Keeper` keeps an intent's order, and writes the summaries due on a thread of its own, one at a time for a profile, the past days once a day and today when asked, with the summary model else the driving one. | Makes a `Keeper` for the profile's folder with its clients and models; hands it each intent's effects, asks it to summarize when it says it wants to (`keeper::wants_summaries`) or when the Diary page is opened; draws Settings > Diary. |
| Memory Vault | `person/memories`: the record, the file (`memories.json`), the rules, the prompt block, the writer (its prompt, its guards, its changes). The conductor reads the memories from the run's folder (`RunOptions::keeping`) as a run starts and offers nothing to keep. `intend` sends an open answer to the run only, and keeps no yes or no, where the vault keeps memories (`MissionVault::keeps_memories`). `Keeper::run_ended` runs the writer after a run and hands back the mission's change; `Keeper::intended` takes back a memory the person forgot. Mission lines: `Change::Remembered`, `Line::Remembered`, `Intent::Forget`. | Hands the run its profile's folder, tells the keeper a run ended and records the change it hands back, draws the line with Undo and Settings > Memory Vault, and moves its own `vault.json` notes into the Memory Vault once. |
| Key Vault | `person/keys`: the entry without its values, the file (`keys.json`), a tool for each entry, the checks and asks of a call, the use at the point of use, the scrubbing and the painting over. A port gives a value when it is used. | Keeps the values in the system's credential store (the port), draws Settings > Key Vault, moves its private notes in. |

The iPhone uses the same harness parts once its app keeps a profile folder and a Keychain port: a step after these.

## 4. Diary

### 4.1 What is an order

- Words the owner types to the agent in the panel's or Full Agent's composer (later the iPhone's): a new task
  (`Intent::Type` with no run going on) and words sent to a run at work (`Intent::Type` that becomes
  `RunCommand::Message`).
- Not an order: the agent's words; the pages; the answers to the agent's questions (a private one above all); button
  presses (Allow, Skip, Yes, No); the runs of a scheduled task (its order was the schedule); anything from a private or
  Tor window or a guest.

### 4.2 The record

```json
{ "day": "2026-12-17", "at_ms": 1797490000000, "view": "panel", "mission": "m-3f2a",
  "text": "Find a flight to Busan on Friday, a morning one if possible" }
```

The text is the owner's words, with what looks like a secret replaced (`learn::redact`: card and identity numbers,
long tokens) and any Key Vault value taken out. It is kept at once.

### 4.3 The day's summary

- One model call a day, on the summary model the owner chose (else the driving model), in the owner's answer
  language.
- It says what the owner asked for that day, grouped by subject, in at most 8 lines, in their terms. No outcomes, no
  pages, nothing the agent did.
- A past day is summarized at the first chance after it ends (Sid starts, or the first order of a new day). Today is
  summarized when the owner opens the Diary and today has orders its summary does not cover. A day given orders after
  its summary is due again.
- The summary is redacted as the orders are.

### 4.4 Settings > Diary

Days, newest first: the date, the number of orders, the summary, and the orders word for word folded under it.
*Delete this day* stays, and so does the link to each run's steps and screens (Settings > System > Runs). The run log
(`DiaryEntry`) is no longer written, and its old entries go with it. The diary is kept on this computer, every day,
until the owner deletes it.

## 5. Memory Vault

### 5.1 A memory

```json
{ "id": "m-7f3a9c", "kind": "preference", "text": "Aisle seats on flights.", "site": null,
  "source": { "by": "ai", "day": "2026-12-17", "words": "I always take an aisle seat" },
  "pinned": false, "created_ms": 0, "updated_ms": 0, "used": 3, "last_used_ms": 0 }
```

- **Kinds**: `instruction`, how the agent works for the owner ("Ask before any purchase over 100,000 won.");
  `preference`, what they like or choose ("Aisle seats on flights."); `fact`, what holds of them and a later task
  needs ("Lives in Mapo-gu, Seoul.").
- **Form**: one sentence that stands alone, at most 300 characters, in the language the owner wrote it in; `site` when
  it is about one site only (a registrable domain).
- **Pinned**: the owner wrote or edited it, and the AI does not change or remove it.
- **No secrets**: never a card, account or identity number, a password or a code. Those belong in the Key Vault.

### 5.2 How the AI decides

- **When**: at the end of each run of a mission that had the owner's words, after its answer is shown, so it delays
  nothing (in the conductor, where the Keep offers are made today). Not for a scheduled run, not in a private window.
- **What it reads**: the owner's words of that run only (its order, the words sent while it worked, the answers to its
  questions with the question asked, the yes-or-nos), redacted, with private answers left out; the memories as they
  stand (id, kind, text, site, pinned); today's date. Never a page, a tool's answer or the agent's own words, so a page
  cannot write a memory.
- **What it answers**: a list of changes, most often empty: `add` (kind, text, site), `update` (id, text), `remove`
  (id). It keeps what will matter to later orders (a standing instruction, a lasting preference, a fact a later task
  needs) and whatever the owner asks it to remember; it updates or removes what the owner contradicts or asks it to
  forget; it leaves out what concerns this task alone ("on Friday", "this hotel"), and sensitive matters of the owner's
  (health, beliefs, money) unless they ask it to remember them.
- **Guards, in code**: at most 3 changes a run; a pinned memory is not touched; an unknown id is dropped; a text with
  a secret-like value is dropped, and the run says to keep that in the Key Vault; a text the store already has
  (compared normalized) is not added again; at most 500 memories.
- **Model**: the summary model, else the driving model; one call.

The panel and Full Agent show one quiet line when something changed: "Memory: added “Aisle seats on flights.” ·
Undo". Undo sends `Intent::Forget`.

### 5.3 How a run uses them

Every route's prompt (talk, browser, connected apps, research) gets the memories as one block, in place of today's
"Details of the person": instructions first, then preferences, then facts, each with its reference
(`memory:m-7f3a9c`), so that the board and the run's resources show which it used (`MemoryUse`). Up to 8,000
characters; past that, the pinned ones first, then those of the site in view, then the most used and the most recent,
and a line says how many were left out. A run reads them as it starts, so the front of its prompt stays the same
while it works.

### 5.4 Settings > Memory Vault

The memories by kind, each with where it came from (an order on a day, or the owner), with Edit (which pins it), Pin,
Delete and *Add a memory*. A switch, on by default, lets the AI keep memories by itself.

### 5.5 What happens to today's vault

- Open notes become pinned `fact` memories, with their path as the source; a note of many lines stays whole.
- `Answers/` notes become pinned `fact` memories ("title: answer").
- Private notes move to the Key Vault (§6.8).
- Files stay as they are, as the *Files* part of the page, for runs to upload, with their memos, stars and locks. They
  are documents, not memories.
- The Keep card goes: the answers the agent typed are not the owner's words. A detail's card still gives the run that
  asked the owner's answer; whether it becomes a memory is the writer's call.
- `vault.json` stays as it was, as a backup, until the owner deletes it.

## 6. Key Vault

### 6.1 An entry

```json
{ "name": "personal_visa", "label": "Personal Visa card", "kind": "card",
  "parts": ["number", "expiry", "cvc", "holder"], "sites": ["shop.example"], "ask": "every_time",
  "http": false, "created_ms": 0, "last_used_ms": null, "uses": 0 }
```

- `name`: the key. Lowercase letters, digits and `_`, made from the label, unique. Its tool is `key-<name>`.
- `kind`: a template for its parts and their checks. `card` (a number that passes the Luhn check, the expiry, the CVC,
  the holder), `token` (an API key), `number` (an identity or account number), `text` (anything else). `token`,
  `number` and `text` have one part.
- `sites`: where it may be used, as registrable domains or hosts, on https pages only. With none, any https site, and
  then it is asked every time whatever `ask` says.
- `ask`: `every_time`, `once_per_task` or `never` (used on its sites without asking). By default a card, a number and a
  text are asked every time, and a token once per task.
- `http`: a token may also be sent in a request to its hosts (§6.5).

### 6.2 Keeping it

- **The values** are in the system's credential store, one item a part, beside the private notes: the Mac's
  Keychain (service `org.sid.browser.vault`, account `<profile>:key:<name>.<part>`, which no note's account can be),
  Credential Manager on Windows, the Secret Service on Linux, the Keychain on the iPhone later. The system encrypts
  them, apart for each profile. On the Mac, a card's part is read for a run only after Touch ID (or the Mac's
  password), once a card for the run (`vault/keys.rs`).
- **The entry**, without its values, is in `keys.json` in the profile's folder. The harness makes the tools from it.
- **A value is read when it is used**, not when the run starts (today every private value is copied in at the start).
  The platform's port gives one part as `Zeroizing<String>`, and the run's copy is wiped when the typing or the
  request is done. The scrubber keeps the values used in the run, to take them out of what comes back, and wipes them
  when the run ends.
- **Nowhere else**: not in a prompt, the history, a fold's summary, a mission's snapshot or `state.json`, the trace,
  the diary, a memory or a log line. A call is recorded by its key, part and target only
  (`key:personal_visa.number`). Nothing that holds a value prints it: like `Secrets`, it says only how many it holds.
- **In Settings** a value is typed into a masked field and never shown again. (*Reveal* is not built: a value is
  entered again to change it.)

### 6.3 A tool for each key

At the start of a run the harness makes one tool for each entry, listed with the connected tools (a new
`ResourceKind::Key`), for example:

```
- key-personal_visa: Key · Personal Visa card — Types a part of the owner's Personal Visa card into a field of the
  page, on shop.example only. You never see the value, and no answer holds it. Arguments: {"part": "number" |
  "expiry" | "cvc" | "holder", "element": <the field's id in your look>}. The owner is asked each time.
```

The prompt names the keys, their parts and their sites; never a value, its last digits or its length.

### 6.4 Where it is used: a page

1. The call is checked: the entry and the part exist; the page in view is https and of one of the key's sites; the
   element is an editable field of the last look (or a point on the screen, for a run that reads only the screen).
   Otherwise the call fails at once, saying why, and nobody is asked.
2. It is asked as `ask` says, on the approval card: "Type your Personal Visa card (number) into “Card number” on
   pay.shop.example?", with *Allow once*, *Allow for this task* and *Don't allow*. A no holds for the task, as a
   tool's does today.
3. It becomes the harness's typed-by-key action on that element (`Kind::Type { vault }`), so it goes through the gate,
   the ledger and the trace as a private detail does today. The run's browser focuses the field, asks the port for the
   value, types it and wipes its copy.
4. The model reads "Typed Personal Visa card · number into element 12." The click on Pay that follows is the gate's to
   ask about, as every step that cannot be undone is.

### 6.5 Where it is used: a request (tokens)

A token with `http` may be sent in a request the model writes, `{"part": "token", "method": "POST", "url":
"https://api.example/v1/…", "headers": {"Authorization": "Bearer {{value}}"}, "body": "…"}`. The harness sends it
only to an https host of the key's sites, with `{{value}}` filled in the headers or the body (never the address), and
gives the model the status and the body with the value taken out. A request to another host fails before anyone is
asked.

### 6.6 What comes back

- **Text**: the look's page map, its focused field, its notes and the results of the actions and tools lose every value
  used in the run, as now, and also its other spellings: a run of digits with spaces, dashes or dots between them
  (`4242 4242 4242 4242`), and a token in another case.
- **Pictures**: before a screenshot reaches the model or the run's folder, the harness paints over the box of every
  node whose text or value held a value, and over the field a key was typed into while the page stays the same. A
  payment field in another site's frame, which the map may not read, is covered by the second.
- The tab the owner sees is the page as it is: only what the model and the run's folder are given is painted.

### 6.7 Logs and transcripts

The value never goes through the model, so no transcript holds it. Nothing the platform logs formats a value (§6.2).
The diary and the memory writer read the owner's words through the same scrubber. A value lives in memory only while
it is typed or sent, and in the scrubber until the run ends.

### 6.8 What moves in

- Each private note becomes an entry of kind `text`, with no sites and asked every time, which is how it behaves
  today. Its Keychain item is copied to the new account, and the old one deleted once the copy reads back the same.
- When a run asks for a private detail (the Secret card), the owner's answer is kept as a new Key Vault entry
  (*Save to Key Vault*, on), for the page's site and asked every time, and the run types it by key at once, as today.
- Saved passwords stay in Settings > Passwords. The mail code (`mail_code`) stays as it is.

### 6.9 Not in this plan

Each is a plan of its own when the owner wants it: syncing the three parts to the owner's other devices (the Key
Vault end to end encrypted, as passwords are, needs a collection on sid-server); offering the keys to other AI apps
through `sid mcp`; the agent typing the saved passwords of Settings > Passwords; payment networks' tokens in place of
a card's number.

## 7. Steps

Each step is built and unit tested before the next. The app is not run by an agent: the owner tries it by hand.
Harness commits come first, on `sid-harness`'s local `main`; the app's are on `sid`'s current branch, which builds the
sibling harness, each with its version bump.

| Step | What | Tests |
|---|---|---|
| D1 | Harness: `person/diary` (order, day, file, redaction, due days, the summary's request and reading); `Effects::order` in `intend` | which intents are orders; a card number is redacted; a past day is due, today only when asked; a day with orders after its summary is due again; a summary's request holds that day's orders only, and the language |
| D2 | App: orders recorded from the effects (not from a private window or a guest), summaries in the background, Settings > Diary, `DiaryEntry` no longer written, the Korean words | the page from a fixture diary; no order from a private window; the locale tests |
| M1 | Harness: `person/memories` (record, file, add, update, remove, pin, use), the prompt block with its budget and order, `memory:` references | the block's order and budget; pinned first; a reference counts as a use |
| M2 | Harness: the writer (the owner's words only, the request, the changes, the guards), `Told::Remembered`, `Change::Remembered`, `Intent::Forget` | with a scripted model: an add, an update, a remove; a pinned memory untouched; a secret dropped; no page word read; at most 3 |
| M3 | App: Settings > Memory Vault, the chat's line in both views, runs given their memories, the move out of `vault.json` | the page; the move on a folder holding today's vault; the line's intent |
| K1 | Harness: `person/keys` (entry, file, port), a tool for each entry, the checks, the ask and the typing where it is used | a call off its sites is refused unasked; asked once per task; the typed action carries the key and no value; neither the tool's answer nor the trace holds a value |
| K2 | Harness: the scrubber's other spellings, and the painting over | a spaced card number is taken out; the boxes are painted and the rest of the picture is not |
| K3 | App: the credential store for keys, Settings > Key Vault, the move of the private notes, *Save to Key Vault*, runs reading a value where it is used | the store behind a fake; the move on a test folder; the page; no value in the run's kit |
| K4 | Harness: requests with a token (§6.5) | another host refused; the value in no answer |

### 7.1 What was built (2026-12-17)

Built and unit tested; nothing was run in the app (the owner tries it by hand). Commits stopped after M3 at the owner's
word ("Never ever commit until this work is completed"), and the rest was committed when the work was done and the
owner said to: harness 4f77486, app 1.91.0.

| Step | Where | State |
|---|---|---|
| D1 | harness `person/diary`, `Effects::order` | committed a86d418 |
| D2 | app Diary page, orders, summaries | committed 8a7fe92 (1.89.0) |
| M1 | harness `person/memories`, the prompt block, `memory:` references | committed ac2f4c0 |
| M2 | harness `memories::writer` | committed f892684 |
| M3 | harness mission line and Undo (703e75c), `answer_sent` (fc21b08); app page, line, move (6c5212b, 1.90.0) | committed |
| R | harness `mission::Keeper`, `RunOptions::keeping`, `MissionVault::keeps_memories`, no Keep offers; app hands the keeper the folder, clients and events (§3) | committed 4f77486; app 1.91.0 |
| K1 | harness `person/keys` (entry, file, port, tools), a key's call as a click and typing (`engine/run/keyed.rs`), the gate's sites and asking, `Secrets::with_keys`, uses counted | committed 4f77486 |
| K2 | harness other spellings (`secrets/spellings.rs`), painting over (`secrets/paint.rs`), `focusBox` in `page.js` | committed 4f77486 |
| K3 | app Keychain port with Touch ID for cards (`vault/keys.rs`), Settings > Key Vault, private notes moved in | committed (1.91.0) |
| K4 | harness a token's request to its hosts (`keys/request.rs`, `conduct/key_tools.rs`), `RunOptions::key_values` | committed 4f77486 |

Tests: harness 739 unit tests, 729 pass; the same 10 that failed before this work still fail (verification and intake tests
of other work, `scripts_see_every_document` with no `app/` beside it), none new; its integration tests and
`page.test.mjs` pass. App: desktop 834, agent-home 55, browser-core 309, memory-vault 51 pass; mobile-bridge's
`the_web_view_is_asked_as_the_harness_asks_a_page` fails on the harness's browse changes of other work (7c8c024 and
before), as it did before this work.

Where the build differs from the plan above: a private detail answered on a Secret card is kept as a private note for
the run that asked, as before, and moves to the Key Vault when the vault is next handed to a run or shown; a key with no
sites is used on any https page and asked about every time; a token is sent in a request only when it names hosts.

## 8. For the owner to decide

The recommendation comes first in each.

1. **What is an order**: new tasks, and words sent to a run at work. Not the answers to the agent's questions, button
   presses or scheduled runs.
2. **Memory kinds**: instruction, preference and fact. Or only the first two, as the owner's words have it.
3. **Automatic, with a line and Undo**: no card before a memory is kept; a switch in Settings turns it off.
4. **Files** stay beside the memories, as Files; the Keep card goes.
5. **Asking**: a card, a number and a text every time, a token once per task; and Touch ID on the Mac before a card is
   typed.
6. **Requests with a token (K4)**: now, with the rest.
7. **Later, as plans of their own**: sync, `sid mcp`, saved passwords for the agent, payment tokens.
