# Connected Apps: the browser's sign-ins and MCP apps on one page

**Status (2026-12-17):** agreed, and built, G4 included (§10.1). The owner set the rules of §1 and said yes to the
plan with every recommendation of §11 ("추천안대로 진행"), then to G4 at once, before a run of the calendar skill with
a login ("지금 바로 진행").

The owner asked for a "Connect apps" page like the ones other assistants have: a list of apps, each connected in a
click. Sid has the parts but not the page. Its agent already uses Gmail, Google Docs and Sheets, Slack, X, Notion and
YouTube through the browser's own sign-in (`sid-harness/docs/skills.md`), and it can call MCP servers. But Settings >
Connected Apps shows a Google OAuth form and a link to a form that takes a server's address and a pasted token
(`crates/desktop/src/pages/settings/connections.rs`). This plan makes one page that lists every app the agent can use,
says which are connected and for whom, and connects the others. It needs no contract with any vendor, and no setup from
the person beyond signing in.

## 1. The owner's model

1. **One page** lists the apps Sid's agent can use, connected or not.
2. **Google Workspace, listed in full.** Signed in to Google in Sid means connected, and the page says with which
   account. Not signed in: a Sign in button that guides the person through Google's own sign-in in a tab.
3. **Slack, X and the other sites Sid has a skill for work the same way.**
4. **An app with no other way in connects through its MCP server.** The owner named Notion as the example, "if this is
   the only way". For Notion it is not: the `notion` skill already reads and writes Notion with the browser's
   sign-in, so Notion is listed as Slack is (§11.1). MCP is for apps Sid has no skill for.
5. **No Microsoft.** Outlook, OneDrive, Teams and Entra ID are out of this plan, by the owner's word.

## 2. How others connect hundreds of apps

No assistant signs a contract for each app. Four routes carry their lists:

- **The vendor runs an MCP server, and the client signs in with OAuth's standard steps.** Notion, Linear, Atlassian,
  Asana, Stripe, Sentry and many others run their own servers (Notion's is `https://mcp.notion.com/mcp`). MCP's
  authorization lets any client connect without being registered first. Protocol 2025-11-25 is the newest version
  Sid's client speaks (`services/mcp.rs`). The server answers 401 and names its authorization server (RFC 9728). That
  server's metadata (RFC 8414) says how a client registers: with a **client ID metadata document**, or with **dynamic
  registration** (RFC 7591). A client ID metadata document is a JSON file at an HTTPS address the client owns, and its
  address is the client's id. The person signs in on the vendor's page (PKCE, RFC 7636). The client gets a token for
  that one server (RFC 8707) and refreshes it. So an assistant's list of these apps is mostly addresses and icons: the
  vendors did the work.
- **First-party connectors** cover a few apps (Gmail, Drive) with the assistant's own OAuth client, which Google
  verifies. Gmail's and Drive's restricted scopes add a security assessment every year. This is the "special contract"
  the owner had in mind. It is a review, a cost and months of waiting, not a contract.
- **Integration companies** (Composio, Pipedream Connect, Nango and others) register the OAuth clients of thousands of
  apps and keep each user's tokens on their servers, for a fee. Lists of "2,000 apps" come from them.
- **The computer's own apps** (Calendar, Contacts, Notes, Messages) connect through the system's frameworks and its
  permission prompts, with no server at all.

Sid has a fifth route that none of them has: the browser is already signed in. Its skills call a site with the session
the person's tabs use. They need no client, no review and no token (`skills.md` §1). This plan puts that route first,
and uses the first route for apps that have no skill. It takes neither the second route (§8) nor the third: an
integration company would hold the person's tokens on its servers, and Sid keeps them on the Mac.

## 3. Today, and where it differs

| | Today | This plan |
|---|---|---|
| Settings > Connected Apps | A Google row with Gmail, Calendar and Sheets boxes and Connect Google, and a row that links to Plugins & MCPs | Every app the agent can use, each with its state and one button: Connected (with the account), Sign in, Connect or Reconnect |
| Google | An OAuth client of Sid's (`services/google.rs`, PKCE and a loopback address) asks for `gmail.readonly`, `calendar.readonly` and `drive.file`. Its consent screen is in Testing: at most 100 test users, and a new sign-in every 7 days (`google-client.md`). Runs get two tools with no arguments: the recent inbox and the upcoming events (`conduct/toolbox`, `Connected::Google`) | Google's apps through the browser's sign-in: the existing skills (Gmail, Docs, Sheets, Contacts, YouTube) and three new ones (Calendar, Drive, Slides). The OAuth connection is taken out (§8) |
| The browser's sign-ins | Ten skills use them (`skillset::SKILLS`), but nothing shows whether Sid holds a login. A run that finds none asks the person to sign in (`skillset/sign_in.rs`) | The page says for each app whether Sid holds a login and for whom, and the person signs in from there |
| MCP servers | Added by hand on Plugins & MCPs: a program to launch, or an HTTP address with a pasted bearer token (`services/mcp/http.rs`). No OAuth, no refresh and no list of apps. Tools' `annotations` are dropped, so every call is asked about | A catalog of apps with their servers. Connect signs in with OAuth (§7.1), and a tool's read-only mark is kept. Adding a server by its address stays, on the same page |
| What a run gets | Every tool of every server that is turned on, each described with its schema | Each connected app as one line, and its tools when the request is about it or the run asks for them (§7.3) |

## 4. Where the parts live

This follows the harness-first rule (`agent-core.md`): decisions are `sid-harness`'s. The app keeps the tokens, makes
the requests, draws the page and sends intents.

| Part | `sid-harness` | The app (the Mac first) | The website |
|---|---|---|---|
| Apps signed in with the browser | Each skill declares the cookies that show a login is held, and the call that names the account (§6.1). A new module, `connect`, holds the list of apps and their groups, works out each app's state from the port's answers, and makes the page's snapshot and intents | A port that gives the cookie names a site holds (names only, never values) and makes a skill's account call with no page, outside a run. It draws the page and opens the sign-in tab | — |
| Apps connected with MCP | The catalog (§7.2), each app's state in the snapshot, which of an app's tools a run gets and when it asks (§7.3) | The MCP client's sign-in (§7.1), the tokens in the private store, refresh and revoke | The client's metadata document, and the page the sign-in returns to (§7.1) |
| Google's OAuth connection | `Connected::Google` is taken out (§8) | The data, calendar and sheets parts of `services/google` are taken out; the sign-in clients stay | — |

The iPhone can draw the same snapshot once it has the port and the MCP client. That is a later plan (§9).

## 5. The page

### 5.1 Layout

Settings > Connected Apps keeps its place under "Sid at work". The page is drawn from the harness's snapshot with the
settings pages' existing controls. Each app's icon is its site's favicon, so no brand artwork is bundled. The search
box filters by name, and the chips filter by group.

```
Connected Apps                                                  12 connected
Apps Sid's agent can use for you.
[ Search apps                                        ]
 All   Google   Chat and social   Work   Developer   Design

Google                                    you@gmail.com · you@example.com
  Gmail              Connected                               Agent [on]
  Google Calendar    Connected                               Agent [on]
  Google Drive       Connected                               Agent [on]
  Google Docs        Connected                               Agent [on]
  Google Sheets      Connected                               Agent [on]
  Google Slides      Connected                               Agent [on]
  Google Contacts    Connected                               Agent [on]
  YouTube            Connected                               Agent [on]

Signed in with Sid
  Slack              Connected                               Agent [on]
  Notion             Connected · Team space                  Agent [on]
  X                  Not signed in                           [Sign in]

Apps
  Linear             Issues, projects and cycles             [Connect]
  Jira and Confluence                                        [Connect]
  Figma              Connected · you@example.com             Agent [on]  ⋯

Your servers
  + Add a server by address
```

### 5.2 An app signed in with the browser

- **Connected** shows the account where Sid can name it with no page: Google's addresses, Notion's spaces. It also
  shows the agent's switch, which is the skill's own setting: the same switch as on Plugins & MCPs, on by default as
  today.
- **Not signed in** shows Sign in. Sign in opens the skill's sign-in address (`SiteSkill::sign_in`) in a new tab, and the
  row becomes a short guide: "Sign in in the tab that opened. To use more than one Google account, add each the same
  way. Come back when you are done: Sid shows Connected here by itself." The page checks again when that tab leaves the
  sign-in site or closes, and when the page is shown again. One Google sign-in connects every Google app.
- **No sign-out button.** Signing out is done on the site itself (§11.4).
- **Nothing is loaded out of sight to check.** The page reads only cookie names and calls with no page, so opening
  Settings never loads X or Slack in a hidden browser (`ui-cpu.md`).
- A run that finds no login still asks the person to sign in, as today (`engine/run/sign_in.rs`).

### 5.3 An app connected with MCP

- **Connect** runs the sign-in of §7.1 in a new tab. The row says "Finish in the tab that opened", then shows Connected,
  with the account if the server names one.
- **Reconnect** shows when the token cannot be refreshed. **Disconnect** revokes the token where the server allows it,
  and forgets it.
- The ⋯ menu lists the app's tools, each with its own switch, as Plugins & MCPs does today.

### 5.4 Servers added by address

"Add a server by address" keeps today's form (an HTTP address, or a program to launch), moved here from Plugins & MCPs
(§11.7). An HTTP server that answers 401 signs in as in §7.1. The bearer token field stays for servers that take a key.
A guest profile connects nothing, as today.

## 6. Signed in with the browser

### 6.1 What each skill declares

Each skill that needs a sign-in gets two new fields on `SiteSkill`. They are the skill's own, so the agent's logic
still names no site (`no_skill_site_in_the_agents_logic`):

- `signed_in`: the cookies whose presence shows that Sid holds a login, as a host and a name. Examples: Google's
  `SAPISID`, Slack's `d`, X's `auth_token`, Notion's `token_v2`. Step A1 confirms each one against the site. The port
  answers with the names it finds, never a value.
- `account`: the function that names who is signed in, where one works with no page. Today that is Google's list of
  accounts (`googleAccounts.list`) and Notion's accounts (`notion.listAccounts`). Slack's workspaces and X's handle need
  a page, so the page shows those two as Connected without a name.

An app is in one of four states. **Connected**: the cookies are there and the account call, if there is one, named an
account. **Not signed in**: no cookies, or the account call found none. **Checking**: a call is still out. **Off**: the
skill is turned off; the app is listed with its switch off.

### 6.2 Google Workspace

| App | Skill | What it does today | Step |
|---|---|---|---|
| Gmail | `gmail` | search, the inbox, threads; writing happens in a tab | A2 |
| Google Calendar | `google-calendar` (new) | nothing without the OAuth tool | G1 |
| Google Drive | `google-drive` (new) | nothing | G2 |
| Google Docs | `google-docs` | reads documents; editing happens in a tab | A2 |
| Google Sheets | `google-sheets` | reads, creates and writes | A2 |
| Google Slides | `google-slides` (new) | nothing | G3 |
| Google Contacts | `google-people` | looks people up | A2 |
| YouTube | `youtube` | search, details, transcripts, comments | A2 |

The group's header lists the accounts (`google-accounts`). Meet, Chat, Keep, Tasks, Forms and Photos are not listed
until each has a skill (§11.3).

The new skills are built the way `skills.md` describes. Their functions read with no tab: with no page where the site
allows it, else with a page out of sight. Each declares its sites, pages and sign-in. The calls are found in each
site's own web app during its step, and tested on sites made of recorded answers. The owner's own runs are the real
check.

- **Calendar**: the events of a day or a range, the next events, and a search. Making an event is a change, so the
  person is asked first.
- **Drive**: search, recent files and a folder's files; a file's text through the Docs, Sheets or Slides export.
- **Slides**: a presentation's text, slide by slide.

### 6.3 Slack, X, Notion, YouTube

These are listed under "Signed in with Sid" (YouTube is in the Google group). Image Search needs no sign-in and is not an
app, so it is not listed.

## 7. Connected with MCP

### 7.1 Signing in

This runs in the app's MCP client (`services/mcp`), for an app of the catalog or a server added by address:

1. The first request goes without a token and gets a 401. Its `WWW-Authenticate` header names the server's
   protected-resource metadata (RFC 9728), which names the authorization server. That server's metadata (RFC 8414, or
   OpenID's) gives its endpoints.
2. Registration uses the first of these that the server supports (the order the owner chose on 2026-12-18):
   - **Dynamic registration** (RFC 7591), with the listener's exact address, port and all, so that no server has to
     let the port change. The client it registers is kept for that server in the private store.
   - **Client ID metadata document**, for a server that registers no client, or refused to register Sid. Sid's id is
     `https://helpmesid.com/oauth/client.json`, a file on Sid's website: its name, its policy and terms, its redirect
     address with no port (`http://127.0.0.1/callback`, which RFC 8252 lets any port match), and
     `token_endpoint_auth_method: none`. Nothing is registered anywhere.
   - **A client registered once by hand** at the vendor (free, and not a contract), with its id in the catalog entry.
   - **A key** that the person pastes, for an app that takes one. It is kept with the server, as today's bearer token
     is.
3. The authorization request carries PKCE (S256), a `state`, the server's address as `resource` (RFC 8707) and the
   scopes the server names. It opens in a new Sid tab, where the person is usually already signed in to the vendor.
4. The redirect address is `https://helpmesid.com/oauth/callback`. The tab's request handler catches the navigation to
   it before it is sent, checks `state` and closes the tab. The website's page at that address is only for a sign-in
   finished in another browser: it tells the person to go back to Sid, and keeps nothing (the code is useless without
   the PKCE verifier that only Sid holds). A server that refuses this address gets the loopback address that Sid's
   Google sign-in uses (`google/loopback.rs`).
5. The tokens go in the profile's private store (encrypted, with its key in the Keychain; `private_data`). They are never
   in a log, a prompt or a trace. An expired token is refreshed before a call. If the refresh is refused, the app shows
   Reconnect. Disconnect revokes the token (RFC 7009) where the server offers that.
6. `tools/list` keeps each tool's `annotations` (`readOnlyHint`, `destructiveHint`, `title`) for the harness.

### 7.2 The catalog

The catalog is a file in the harness (`connect/catalog.json`), next to the skills. Each app has an id, a name, a one-line
description, a group, its server's address, the site whose favicon is its icon, and the registration kind from §7.1
(with a client id for one registered by hand). An app ships only after its entry was checked against the vendor's own
documentation and a sign-in was tried. The step's commit lists each check.

Candidates, to check in M3: Linear, Jira and Confluence (Atlassian), Asana, monday.com, Figma, Canva, HubSpot, Intercom,
Stripe, Sentry, Vercel, Cloudflare, Box, Zapier and GitHub. Apps Sid has a skill for (Notion, Slack) are not in the
catalog (§11.1).

### 7.3 What a run gets

This is harness work, in `conduct/toolbox` and `start/intake`:

- Each connected app is one line in the run's list of apps ("Linear: issues, projects, cycles"), as a skill is one line
  until it is read. The run gets the app's tools when the intake finds the request is about the app, or when the run
  asks for them. Fifty tools from four apps no longer sit in every prompt.
- A tool that a catalog app marks read-only is called without asking, as a skill's reads are. Any other call is asked
  about once a task for that app (grant `app:<id>`, like `skill:<name>`). In auto mode it goes ahead, as Sid's other
  actions do. A server added by address still asks about every call, because its marks are only its own word.
- What an app answers is content, like a page's text: the run reads it and never takes orders from it.
- A scheduled run reaches only the apps its task names, just as its gate holds a script to its skills' sites.

## 8. Google's OAuth connection is taken out

With Google's apps signed in through the browser, Sid needs no OAuth client of its own for them. That means no
verification, no security assessment, no test-user list and no new sign-in every 7 days. Step G4 comes after Calendar
has its skill (G1) and Sheets' writes go through the page (the `google-sheets` skill's write without the native
provider). G4 takes out:

- the Google row of the page;
- the data, calendar and sheets parts of `services/google`;
- the tab browser's Sheets provider (`with_sheets`);
- `Connected::Google` and its two tools;
- the Gmail client's part of `google-client.md`.

Kept Google tokens are revoked and forgotten the first time a G4 build opens. The Sid Account's Continue with Google
uses another client, and it stays.

## 9. Not in this plan

- Microsoft (Outlook, OneDrive, Teams, Entra ID): left out by the owner's word, 2026-12-17.
- This Mac (Calendar, Reminders, Contacts, Notes and Messages through macOS's frameworks): a plan of its own.
- The iPhone's page: after the Mac, drawing the same snapshot. Its MCP sign-in would use its web view or
  `ASWebAuthenticationSession`.
- A catalog fetched from Sid's server, and syncing connections between devices: later plans (§11.5, §11.8).
- Integration companies: not used (§2).

## 10. Steps

Each step is built and unit tested before the next. The app is not run by an agent: the owner tries it by hand.
Harness commits come first, on `sid-harness`'s local `main`. The app's commits are on `sid`'s current branch, which
builds the sibling harness, each with its version bump. The website's change is deployed only on the owner's yes.

| Step | What | Tests |
|---|---|---|
| A1 | Harness: `SiteSkill::signed_in` and `account` for the skills that sign in; `connect` with the apps, groups, states, snapshot and intents (sign in, the agent's switch) | A profile with Google's cookies: every Google app is Connected, with the accounts. No cookies: each app shows Sign in with its skill's address. A skill that is off shows off. No cookie value leaves the port. The guard test still passes |
| A2 | App: the port (names only from CEF's cookie manager; the account calls with no page, outside a run), the page drawn from the snapshot, the sign-in tab and its guide, the check when that tab moves on or closes, the switch writing the skill's setting, and the Korean words | The page from a fixture snapshot. The port gives names only. The locale tests |
| G1 | Harness: `google-calendar` | On a site made of recorded answers: a day's events, the next events, a search. An event is made only with leave |
| G2 | Harness: `google-drive` | Search, recent files, a folder; a file's text through its export |
| G3 | Harness: `google-slides` | A presentation's text, slide by slide |
| M1 | App: the MCP sign-in of §7.1, and the tools' annotations | Against a fixture server: the 401, the metadata, the metadata document, the code caught in the tab, the token. Dynamic registration when there is no metadata document. A refresh. A wrong `state` is refused. No token appears in a log |
| M2 | Website: `oauth/client.json` and `oauth/callback` (sid-server) | The document's fields. The page keeps no query |
| M3 | Harness: the catalog, checked entry by entry, and MCP apps in the snapshot (Connect, Reconnect, Disconnect). App: their rows and their tools' switches; servers added by address move here | The catalog parses. Each state. The page |
| H1 | Harness: §7.3 | A run about Linear gets Linear's tools and no others. A read-only call goes unasked; a change is asked about once a task. A server added by address asks as today |
| G4 | App and harness: §8 | No Google row. Sheets writes go through the page. Old tokens are revoked once |

### 10.1 What was built

Built and unit tested; nothing was run in the app (the owner tries it by hand).

| Step | Where | State |
|---|---|---|
| A1 | harness `skillset/app.rs` (`SiteSkill::app`), `connect` (`check`, `Port`, `snapshot`, `intend`) | committed cf436b1, 50afa87 |
| A2 | app `pages/settings/connected_apps.rs`, `pages/operations/connect.rs`, `window/settings/connections.rs`, the Korean words | committed (1.92.0) |
| G1–G3 | harness `skillset/google_calendar.rs`, `google_drive.rs`, `google_slides.rs` and their texts; app the Korean of their lines | committed 93e8f71; app 1.93.0 |
| M1 | app `services/mcp/oauth.rs` (and `oauth/discover.rs`), the grant kept with the server (`services/mcp.rs`), `window/settings/mcp_sign_in.rs`, tools' hints | committed (1.94.0) |
| M2 | sid-server `web/public/oauth/client.json` | merged in sid-server PR #10 (4ae906e) at the owner's yes and deployed 2026-12-18; `https://helpmesid.com/oauth/client.json` answers 200 as JSON |
| M3 | harness `connect/catalog.json`, `connect/catalog.rs`, the catalog's part of the page and its intents; app the rows, their buttons, servers added by address moved here | committed 6b5ee10; app 1.95.0 |
| H1 | harness `conduct/toolbox` (the hints weighed, `toolbox/servers.rs`); app each server's address and hints handed to the harness | committed 725a9d6; app 1.96.0 |
| G4 | harness `connect/agenda.rs` (e2ca17c, bbe771d), the OAuth tools and the Sheets provider gone (bdcb8cd); app the Today rail on the agenda (1.97.0), the OAuth connection gone and its grants revoked once (1.98.0); `google-client.md`, `release.py` | committed |

Where the build differs from the plan above:

- The two fields of §6.1 are one, `SiteSkill::app`, which also holds the app's name, line, group, category and icon
  page. A check asks the platform through `connect::Port`, in the shapes `browse::Page` already answers
  (`session_cookies`, `session_fetch`), and the Mac answers it with its engine's `cookie_names` and `session_fetch`.
- Before the first check every app shows "Checking…", and no button.
- The agent's switch is the harness's `Effect::SetSkill`: the Mac keeps the person's skills in its preferences, as
  Plugins & MCPs does, not in the harness's `skills.json`.
- An app's icon is a tile with its first letter. A settings page cannot show the favicons Sid keeps, and loading one
  from the site would be a request the page makes on its own. The snapshot still names the icon's page, for a view
  that can draw it.
- The older Google OAuth row stays below the apps, titled "Google API access", until G4 takes it out.
- Calendar reads the agenda Calendar serves for embedding a calendar (`htmlembed`), and making an event is
  `createUrl`: Calendar's own editor with the event filled in, which the person saves in a tab. The skill itself
  changes nothing, so it asks no leave.
- Drive reads the list each Drive page holds for its first view (`_DRIVE_ivd`); a file is read with the skill of its
  kind, from the address the list gives.
- The shapes of Calendar, Drive and Slides were read from what Google serves without a login on 2026-12-17 (a public
  calendar, a public folder, a public presentation). What only a login shows is the owner's runs to check.
- The MCP sign-in's code comes back to Sid's listener on this computer (`http://127.0.0.1:<port>/callback`, as Google's
  sign-in does), not to `helpmesid.com/oauth/callback` (§7.1 step 4, §11.6). This works before the website has its
  pages (M2 was deployed after the sign-in was built), and the code never leaves the Mac: a tab caught at the website's
  address would have sent it there first. The server's sign-in page still opens in a Sid tab, and closing the tab gives
  the sign-in up. Sid's client ID metadata document lists that address, and is used only when a server takes such
  documents and the document is on the website; otherwise Sid registers dynamically, with the listener's exact address.
- Since 2026-12-18 Sid registers dynamically first, and uses its client ID metadata document only with a server that
  registers no client or refuses Sid (§7.1 step 2, the owner's choice once the document was up): a server that matched
  the listener's address port and all would have refused the document's address.
- A server added by its address with no key is asked first whether it wants a sign-in: one that answers 401 is signed
  in to in a tab, and kept with its grant; one that answers is kept as before. A tool call renews an access token that
  runs out, and once more when the server answers 401; a renewed token is saved with the server. Removing a server
  revokes its grant where the server offers that.
- Each tool's `readOnlyHint` and `destructiveHint` are kept with the server; H1 hands them to the harness.
- The catalog's sixteen apps were checked on 2026-12-17 without signing in: each server answers a request with no
  token by 401, names its sign-in, does PKCE with S256 and registers Sid by itself. Asana, HubSpot, Box and GitHub
  register no client by themselves, so they are not in it (a client registered by hand would bring them in: the
  catalog has a field for one). A sign-in to each is the owner's run to try.
- The apps that move money (Stripe, PayPal, Square) are marked in the catalog to ask about each change (H1).
- The website keeps no callback page: the Mac's code comes back to its listener. `client.json` is all M2 adds.
- H1 asks with the grants the harness already has: a catalog app's tool that changes something is asked about once a
  task for that tool (not once for the whole app), and an app that moves money, or a server added by its address, is
  asked about each call. The router reads a line for each server. A run is not yet given an app's tools only when it
  asks for them: when a run would get more than forty servers' tools, it gets those of the servers its request names
  (all of them when it names none, as before). Giving a run an app's tools on its asking needs the engine's grants to
  know the tool a call is for, and is left for a later step.

### 10.2 G4, as it was built

The Google OAuth connection had one more user the plan missed: the Full Agent's Today rail read the next two days of
each account's calendar through it. G4 went in two parts:

1. The Today rail reads the agenda through the calendar skill, with the browser's sign-in and no page
   (`connect::agenda`, asked through the window's `session_port`, as Connected Apps' check is). A timed event shows
   an hour long, since the agenda gives no end; nothing is read while the person has the calendar skill off.
2. The connection came out as §8 says: the "Google API access" row and its actions, `services/google`'s data, calendar
   and sheets parts and its Gmail client, the Sheets provider, `Connected::Google` and its two tools, the router's
   mail and calendar lines of those tools, and the Gmail client of `google-client.md` and `release.py`. An account
   connected that way is revoked at Google and forgotten the first time a window of the new build opens its private
   store (`services::google::retire`). The Sid Account's Google sign-in and the listener (`google/loopback.rs`, which
   the MCP sign-in uses too) stay.

The owner asked for G4 before a run of the calendar skill with a login: whether Calendar's agenda for embedding gives a
signed-in account its own calendar is still the owner's run to see. If it does not, the rail shows no events and
Connected Apps still shows Google Calendar connected; the skill's error then says to read Calendar in a tab.

## 11. For the owner to decide

The recommendation comes first in each.

1. **Notion** is listed as a browser sign-in (the `notion` skill), with no MCP. Notion's own MCP server can become a
   catalog entry later, if the skill's calls stop working.
2. **Google's OAuth connection is taken out** (§8), once Calendar has its skill.
3. **Google apps without a skill** (Meet, Chat, Keep, Tasks, Forms, Photos) are not listed, and there are no "coming
   soon" rows.
4. **No sign-out button**: only the agent's switch. Signing out is done on the site.
5. **The catalog ships inside Sid** (in the harness), each entry checked. A catalog fetched from the server is a later
   plan.
6. **The MCP sign-in opens in a Sid tab** and is caught at `helpmesid.com/oauth/callback`. The loopback address is only
   for a server that refuses it.
7. **Servers added by address move to Connected Apps**, and Plugins & MCPs keeps the skills.
8. **Tokens stay on this Mac** for now. Syncing connections with the Sid account (the "sync everything" rule) is a
   later plan.
9. **Order**: A1, A2, G1–G3, M1–M3, H1, G4.
