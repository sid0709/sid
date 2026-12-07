# Notion through the person's own signed-in Sid browser

A person who is signed in to Notion in Sid needs no token, MCP server or OAuth grant for the agent
to find, read and write their pages. The agent calls Notion's own web API **from inside the
browser**, so Chromium sends the profile's session with each call, as it does for Notion's own
scripts. No page of Notion's app is opened or shown, and the tab the person is looking at keeps its
page and its focus.

The official token connection (Settings > Connected apps > Notion) stays an optional, separate way
in. When a run has both, the tools are the same names (`notion_search`, `notion_page`,
`notion_query`, `notion_create_page`, `notion_insert`), so the skill text applies to either.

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
  before it reaches the page, and the model never writes a request: it picks one of five tools, and
  `services/notion_session` builds the request.

## Pieces

| Piece | Where | Does |
| --- | --- | --- |
| Request in a page | `engine-cef/src/automation/session.{rs,js}` | `PageRequest::Session`: a same-origin `fetch` with the page's session, awaited, returned as status and text. |
| Cookie names | `engine-cef/src/cookies.rs`, `runtime/session.rs` | `Engine::cookie_names`: whether a tab's storage holds a Notion session, with no page and no values. |
| Hidden page | `desktop/.../agent/session/hidden.rs` | A tab of the run's container, made out of sight like `read_pages` pages, kept for the run, closed with it (`Run::cleanup`). |
| Calls | `desktop/.../agent/session/channel.rs` | Waits for the page to be of the site, tries a busy read again (never a write), tells a signed-out answer in words the run can act on. |
| Notion requests | `desktop/src/services/notion_session/` | The five tools: request bodies, response reading, Markdown in and out, idempotent writes with a readback. |
| Offering | `sidebar/agent/conduct.rs::offer`, `sid-harness` intake | The router offers the apps route; the sheet starts nowhere (no `start_url`) for what a tool covers, unless the request names a way to go (a sidebar, a row to open). |

## What is not verified against a live workspace

The endpoint shapes for `loadPageChunk`, `syncRecordValuesMain`, `getRecordValues` and
`queryCollection` follow the maintained open-source client `notion-client`. The signed-in `search`,
`getSpaces` and every `submitTransaction` body are from memory of Notion's web app. Each lives in a
small function in `services/notion_session/` and is the first place to look if a live run answers
with a validation error. A call that gets an unexpected answer reports the endpoint, the HTTP status
and the names of the answer's top-level keys, never its values.

The hidden page is made at `/robots.txt` of the site (a small text document with the site's origin,
so the app itself is never started). If the site redirects it elsewhere, a call says which origin
the hidden page showed.
