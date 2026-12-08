# Notion through the person's own signed-in Sid browser

A person who is signed in to Notion in Sid needs no token, MCP server or OAuth grant for the agent
to find, read and write their pages. The agent calls Notion's own web API **from inside the
browser**, so Chromium sends the profile's session with each call, as it does for Notion's own
scripts. No page of Notion's app is opened or shown, and the tab the person is looking at keeps its
page and its focus.

The official token connection (Settings > Connected apps > Notion) stays an optional, separate way
in. When a run has both, the tools are the same names (`notion_search`, `notion_page`,
`notion_query`, `notion_create_page`, `notion_insert`), so the skill text applies to either. The session
has one more, `notion_replace`, which takes back what the run wrote (see "A run takes back what it wrote").

## Rules this keeps

- **Cookies never leave the browser.** The agent never reads, copies, exports or re-sends a cookie.
  The one script that runs in the hidden page (`engine-cef/src/automation/session.js`) gets the
  response's status and text back and reads only the non-secret `notion_user_id` cookie, to name the
  active account in a header, as Notion's own page does. The window is asked whether a session
  exists with the **names and domains** of the cookies only (`engine-cef/src/cookies.rs::names`);
  values are never read out of the cookie store.
- **Nothing is taken from another browser.** The session is the one in the run's own profile and
  container (the container of the tab the run is in). Chrome's or Safari's sign-in is never read;
  with no Notion session in Sid there are no tools, and the browser route asks the person to sign in
  in Sid, as it always did.
- **Not a general fetch.** The call is built by `SessionCall::post` in engine-cef: a POST of JSON
  to a bare endpoint name in `/api/v3/` on one of three Notion origins. Anything else is refused
  before it reaches the page, and the model never writes a request: it picks one of six tools, and
  `services/notion_session` builds the request.

## Pieces

| Piece | Where | Does |
| --- | --- | --- |
| Request in a page | `engine-cef/src/automation/session.{rs,js}` | `PageRequest::Session`: a same-origin `fetch` with the page's session, awaited, returned as status and text. |
| Cookie names | `engine-cef/src/cookies.rs`, `runtime/session.rs` | `Engine::cookie_names`: whether a tab's storage holds a Notion session, with no page and no values. |
| Hidden page | `desktop/.../agent/session/hidden.rs` | A tab of the run's container, made out of sight like `read_pages` pages, kept for the run, closed with it (`Run::cleanup`). |
| Calls | `desktop/.../agent/session/channel.rs` | Waits for the page to be of the site, tries a busy read again (never a write), tells a signed-out answer in words the run can act on. |
| Notion requests | `desktop/src/services/notion_session/` | The six tools: request bodies, response reading, Markdown in and out, idempotent writes with a readback. |
| Offering | `sidebar/agent/conduct.rs::offer`, `sid-harness` intake | The router offers the apps route; the sheet starts nowhere (no `start_url`) for what a tool covers, unless the request names a way to go (a sidebar, a row to open). |

## The fastest way to the end, not the way the request lays out

A request often lays out a way ("open Notion, go through the sidebar to this page, expand it, click the
row"). That is how the person would do it by hand; what they want is the end (the row read, the result
written). A run takes the fastest way it has to the end, and keeps the request's way only when the way is
the point (the request forbids other ways, or asks to be shown, to test or to demonstrate that way).
What the request *limits* (what may not be touched, where a result goes, what it forbids) always holds.
Nothing of this is written for Notion: a connected tool declares the sites whose pages it stands in for
(`Tool::reaches`), and the rest follows from that.

| Layer | What it does |
| --- | --- |
| Task sheet (`sid-harness` `start/prompts/intake.md`) | A way the request lays out is no requirement (it would be checked at the end as evidence of clicking); the approach takes the fastest way, and says to call a listed tool for what it gives. |
| `intake::apply` | A site a tool reaches is not where the run begins (no `start_url`), and the first line of the approach names the tools. A start the person gave stays. |
| `intake::apply_checks` (the apps route) | A run that goes by the connected tools takes no steps from the request's sheet, but is given what its end is checked against (when it is done, what the request asks for, what to watch out for) and the same first line of approach that names the tools. A run on this route had neither: it opened with "Starting by opening Notion", and ended with a record page that left out the closing line and the result page the request listed. The sheet is waited for up to 10 s (`SHEET_WAIT`); a sheet not read in time leaves the run as it was. |
| Writes, asked once (`Agent::offer_tool_grant`) | The sheet says whether the request writes with the tools (`writes_with_tools`). When it does, the person is asked once, as the run goes on, to allow the tools that change something (Notion's create and add) for the whole task: the card is the "Allow for this task" card, and the run does not stop for it. Yes: the writes are made with no question each time. No: they are refused for the task, the run is told what to do instead, and not asked again. A write that comes before the answer waits on the same card. The request is read in 15 to 35 seconds, so a run on the apps is not held for it: the sheet is told to the run when it is read (`Journey::apply_sheet`), and the question is asked then. A run nobody watches (a scheduled task) is not asked: its calls wait as they did. Reads, the clock and Google's tools are as they were. |
| System prompt, "The fastest way to what you need" | Said once for every site: a page that is driven is the slowest way to anything; a direct call (a tool, the signed-in session) comes first, then pages read out of sight (up to five at once, whole), then the web search, then driving the page; independent work is taken in one go; a write is made once, finished, and checked against what the request says it is to hold; what says how the work ended (a summary, a mark of done) is written last; a page that turns out wrong is mended where it stands, not left with a correction beside it. |
| `run::reply` | The first step to a page of such a site (`navigate`, `new_tab`, `read_pages`) is held back once, and the model is told which tools reach it. Asked for again, the page is gone to; a failed tool lifts the hold. |
| `catalog_prompt` and the Notion skill | The same principle, in the words the model reads with the tool list. |
| End check (`gate::completion`) | The checker is shown what the tools returned, and a requirement that names a step on the way is met when what the step was for is reached, by whatever way. |
| Stall limits (`run::look`) | A step that calls a tool is no stalled page: a run that read through tools was once ended as "the page did not change for 6 steps". The same call asked for again and again is told at the third time and ends the run at the fifth. |

`notion_search` shares its results among the spaces it asks, one from each in turn (a large space once filled
the list and the space with the target was never searched), takes `space` (a name or an ID, case and apostrophe
style ignored) when the work belongs to one space, and asks an empty query by last edited with a direction
(a live workspace refused the field without one), then by relevance.

## What a tool returns is not cut

A run was given 17 of the 25 rows of a list of 33 (the answer was cut at 8000 characters, and the line that said
the list went on was in the part that was cut), and read a second time to find the one row it needed. How much
of an answer is wanted is for the tool and the model to say; the harness sets no size on it, and gives it whole
to the model and to the checks (`sid-harness` `engine/tools.rs`). What the tools below read is not cut either:

| Read | Before | Now |
| --- | --- | --- |
| A page (`notion_page`) | 48,000 characters, 2,000 blocks, 8 rounds of children | 4,000,000 characters, 20,000 blocks, 64 rounds: ceilings against a loop in the data, not sizes a person writes to. A page that reaches one says it was cut (`truncated`). |
| Rows (`notion_query`) | 25, or 100 with a filter | 100 are asked for, then 1,000, then 10,000, each only while the database has more than the last answer held (`total`, `hasMore`). A request that Notion refuses leaves the rows already read, and a note says how many (`Only the first N rows were read`); it comes before the rows, since the end of a long answer is what a cut takes. 100 is what a live run read. 1,000 and 10,000 are **not verified** live. |
| Search (`notion_search`) | 20 results in all | 100 are asked of each space, and 20 (what a live workspace answered) when Notion refuses that; the list is not cut. 100 is **not verified** live. |

What a provider cannot take is the one limit left, and it is not guessed at: when the model's provider says the
request does not fit (Anthropic's "prompt is too long", the "maximum context length" of OpenAI and OpenRouter, the
context window of Claude Code and Codex, all read as `ErrorKind::ContextWindow`), the run folds its history, and
then cuts the longest answer of a tool to 40,000 characters and then to 4,000, with a line that says how long it
was and to ask the tool for less. What the history keeps of that look is the cut, so that the next one fits at
once. The spaces a search asks stay at six (the answer lists all the spaces, so a run can name one), and a page
written is still cut at 500 blocks (`parse.rs`): those are not reads.

## A run takes back what it wrote

A run that can only add to a page cannot mend a mistake. A live run (2026-12-08, 08:29) wrote its record page's summary
and a mark of done while the Pro models' chips were still unread, read them next, and could only add: the page ended with
a "correction" above the first mark of done, a second correction above that, and a second full report below. Three
versions of the same summary said three different things, the first still headed "done" over a result that was partial.
The run knew it ("Notion tools cannot edit the old line"), and the end check kept sending it back for a line it could not
remove: the last 9 of its 28 steps were that (two and a half minutes), and the run ended as stuck.

Two things answer it, neither written for Notion:

| Where | What |
| --- | --- |
| System prompt, "The fastest way to what you need" | A page that can only be added to keeps every draft: gather first and write once, finished. What says how the work ended (a summary, a status, a mark of done, a score) is written last, when everything it speaks of is done and checked. A page that turns out wrong is mended where it stands, with the tool that changes what the run wrote when there is one, never left as it was with a correction beside it. |
| `notion_replace` (`notion_session/replace.rs`) | `page_id`, `old`, `new`. `old` is text of the page as `notion_page` shows it (a few words of one block, or whole blocks one after another, whatever their lines and spaces); it must be found once. The children of the page that hold it are written again with `new` in its place (`new` empty takes the text out), in one transaction, and the old blocks go to the trash: `update` with `alive: false`, and `listRemove` on the parent's `content`, the two operations of a block a person deletes in the web app (read out of its own scripts, 2026-12-08). The readback says `verified` and `issues` as the other writes do, and an issue is a block that was to go and is still there. The same call made again writes nothing. |

What it is allowed to take back is the limit, and it is the run's, not the page's:

- **Only what this run wrote.** A block counts when its `created_time` is since the run began (`Run::begun_now`, with a
  minute of margin for the two clocks). Text that was on the page before is refused, with the way left open: add what is
  new with `notion_insert` and say what was not changed. A match that reaches one old block stops the whole call, and
  nothing is written.
- **Only what Markdown says.** A child page, a database, a picture, a toggle or a column is not written again from Markdown, so
  a match that reaches one is refused rather than lose it. The new text is parsed as every write is (500 blocks at most).
- **It is a write.** It is asked about with the others, once, at the start of a request that writes
  (`Agent::offer_tool_grant`): the person allows "Notion · change what was written" together with creating and adding.

Not covered: the official token connection has no such tool, so a run on it still can only add; pages the run did not write;
undoing a replacement (Notion's page history keeps the blocks it trashed).

## A tool that fails is no end of the work

Notion's API is not ours and changes without notice (the first write of this module went to a request the web app
does not have). A tool is a shortcut to the end; the site's own pages are still the way when it is gone. Nothing of
this is written for Notion: it is how the harness treats any connected tool (`sid-harness` `engine/tools/health.rs`).

| Moment | What happens |
| --- | --- |
| A tool fails | The run is told: change the call once if the answer says what to change or to try again; if it says nothing of the kind, do not call it again, and reach the same end through the pages of the sites the tool reaches (or another way, for a tool that reaches none). It is also told to read the destination first, so that nothing is written twice. The hold on going to the site's pages is lifted. |
| The same failure twice, or three failures in a row with no answer between | The tool is **withdrawn** for the run. A call of it is refused at once: the person is not asked, the tool is not called, and the note says what it failed with. Tools of one site that fail with the same words are withdrawn together (the write tools share one request), so the second tool costs one failure, not two. |
| One search | The note of a withdrawn tool allows one web search before the run goes to the page, to learn why the tool failed or how the page does the step. The browser's `search` opens the results in the tab. Its words are the site's name and the error's own words, never a name, title or text from the person's pages: it goes to a search engine. The model does not write a request to the site, whatever the search says: the requests are built by `services/notion_session`, so a search cannot repair a call, only tell the run why it failed and how the page does the step. |
| A withdrawn tool asked for five times | The run ends as stuck, with what to do by hand, rather than asking for ever. |

The Notion skill gives the page route (open the page by the `url` the tools gave, then paste prose and table rows
or type with Markdown shortcuts, and check what the page shows). `SID_REHEARSAL_WRITES=fail` rehearses a Notion
whose write answers 404 with nothing in the answer: the run is to go to the page instead of asking for ever (the
rehearsal ends when it does; Notion's own editor is not simulated).

## What is not verified against a live workspace

A live run (2026-12-07) showed these to work: `getSpaces`, the signed-in `search` for a word (by
relevance), `loadPageChunk` (a page read as Markdown), and the hidden page itself, which is made at
`/robots.txt` of the app's own site. The empty-query search with `lastEdited` and no direction was
refused (HTTP 400), which is why it now sends a direction and falls back to relevance.

A second live run (2026-12-08) read a benchmark's Task List the same way and found `syncRecordValuesMain` and
`queryCollection` (the rows of a database, with and without a filter) working too: every read answered. Its
writes all failed. The first write went to `submitTransaction`, which Notion answered with HTTP 404 and an
answer without words: no request of that name exists in the web app. What the web app sends is
`saveTransactionsFanout` (also `saveTransactions` for old records and `saveTransactionsMain` for the
account's own), with the body `{ requestId, transactions: [{ id, spaceId, debug, operations }] }`. That was
read out of the web app's own scripts, which its service worker keeps in the browser profile
(`profile-1/Service Worker/CacheStorage`: search the cached `app-*.js` and `76888-*.js` for
`saveTransactionsFanout`), together with the operations (`set` at `[]` makes a block, `update` edits it,
`listAfter` and `listBefore` at `["content"]` place it) and the columns a new block must have (`parent_id`,
`parent_table`, `alive`, `type`, `space_id`). `WRITE_ENDPOINT` names it in one place, and the simulation the
tests write into (`notion_session/tests/sim.rs`) knows the web app's requests only, so a write that goes
elsewhere is answered with 404 there too.

A third live run (2026-12-08, 08:29) wrote through `saveTransactionsFanout`: a result page with a table under the record
page, and sections inserted at the start and at the end of the record page; every readback came back verified. Not yet run
live: `notion_replace` (its operations are the ones the web app's scripts show for a deleted block, and the simulation
follows them), a `limit` above 100 for `queryCollection` and for `search` (see "What a tool returns is not cut"), the
properties view of a database row, and `lastEdited` with a direction. The shapes for
`loadPageChunk`, `syncRecordValuesMain`, `getRecordValues` and `queryCollection` follow the maintained
open-source client `notion-client`; the rest are from memory of Notion's web app. Each lives in a small
function in `services/notion_session/` and is the first place to look if a live run answers with a
validation error. A call that gets an unexpected answer reports the endpoint, the HTTP status and, when
the answer has no error name and message, only its shape (empty, not JSON, or the names of its top-level
keys), never its values.
