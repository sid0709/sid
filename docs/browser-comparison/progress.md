# Gap-closing progress

[← Guide](README.md) · [Gaps](sid-gaps.md)

Work on [sid-gaps.md](sid-gaps.md) on the `feat/gap-closing` branch (from `feat/fill-gaps-ai`). Updated after each item so another session can pick up from here.

Status: **todo**, **in progress**, **done** (compiled and unit-tested, not run), **blocked** (with what is needed), **won't do** (with the reason). Nothing here was run: the app was not launched for any item.

## Branch notes

- The base branch did not compile: `app/instance.rs` and the `launches` argument of `poll_engine` were committed without the module declaration or the call. Fixed first (`fix(desktop): wire the single-instance launch handoff`). The main checkout had the same fix uncommitted.
- The base branch was not `cargo fmt` clean; formatted in its own commit.
- `score.py` recounts the tables; `score.py --gaps` lists the basics.

## Checklist of 2026-12-06 (`feat/func-enhancement`)

Closing the "Sid 브라우저 갭 체크리스트" (basis `main` at `8b22ddb`; ids `b:` basics, `f:` features, `x:` extras, `i:` ideas). A row is added when its gap is closed, with what changed and how. Same status words as below: compiled and unit-tested where a test fits, **nothing run**. What cannot be closed in code says what it needs.

| Id | Item | Status | What changed and how |
|---|---|---|---|
| `b:linux-build` | `main` did not compile on Linux | done (compiled on macOS, not on Linux) | `engine-cef/src/client.rs`: the `keyboard` module and its re-export share one `cfg(any(windows, macos))`; other systems get an empty `set_custom_shortcuts`, so `desktop/src/app.rs` stays free of `cfg`. The checklist reproduced the E0432 and compiled this stub on a copy; the CI job below keeps it from coming back |
| `b:ci` | CI | done (workflow not run) | `.github/workflows/ci.yml`: fmt and `clippy -D warnings` on browser-core, mobile-bridge, memory-vault, proxy-relay; their tests on Ubuntu, macOS, Windows; `cargo check -p engine-cef --features check-only` on all three (no CEF SDK needed); on `v*` tags `packaging/build.py` per OS, uploading the archives and `SHA256SUMS` (Windows and Linux experimental). The same clippy and tests pass here |
| `b:chromium-lag` | Engine two majors behind Chrome | partial | Not bumped: that takes CEF 158's SDK download, a rebuild and a run. Added `packaging/cef_lag.py` (pinned vs newest stable `minimal` build in CEF's index, exit 1 past `--max-lag`; tried on a made-up index), `.github/workflows/cef-lag.yml` (Mondays, keeps one `cef-lag` issue open while the pin is too old) and `docs/cef-update.md` (policy, bump steps, smoke checks) |
| `x:import-chromium-family` | Import from Arc, Brave, Dia | done (Arc layout unchecked) | `profile_picker/import/sources.rs` also finds Brave, Arc, Dia, Vivaldi, Chromium and Opera on macOS, Windows and Linux (Arc for Windows is a Store package). New `sources/arc.rs` reads Arc's `StorableSidebar.json` leniently (Favorites and each space's pinned tabs, folders kept); tested on a made-up sample. The Arc and Dia paths and Arc's file layout come from public descriptions, not an install |
| `f:priv-cookies3p` | Third-party cookies blocked from the start | done | `WebPreferences::default()` blocks them (`browser-core/src/preferences.rs`); a profile that already stored a choice keeps it, and the privacy page's exceptions work as before. Test: the default, and an older stored `false` |
| `f:priv-cookie_banner` | Cookie notice banners | done (list not fetched here) | `engine-cef/src/shields/lists.rs` subscribes uBlock Origin's "Cookie notices" list beside the others; the blocker already hides elements and stops requests from its lists. `due()` also fetches when a list file is missing, so an updated app does not wait a day. Test: that rule. The engine ignores scriptlets, so a banner that locks scrolling may stay locked once hidden: Shields off for the site is the way out |
| `f:page-force_dark` | Dark mode for web pages | done (needs a run) | `web.force_dark` (committed in `changes.rs`) with a switch in Settings > Appearance; `engine-cef` sends `Emulation.setAutoDarkModeOverride` to each page with the user agent and time zone (`PageRequest::ForceDark`, `apply_identity`) and clears it when off. Not run: whether CEF applies the override |
| `f:ai-start_page` | Agent box on the start page | done (not run) | `preferences.start_agent` (default off) with a switch in Settings > Start page and in the page's own options; the start page shows an Ask button under the search box (`viewport/start_page.rs`) and `BrowserWindow::ask_from_start` sends the typed text to the agent panel, or opens the panel when nothing is typed. Not in private windows or with AI off |
| `f:priv-report` | Report of what the blocker stopped | done (not run) | `browser-core/src/shield_report.rs` keeps a profile's requests, requests stopped and stopped hosts by day (`Shields/report-<id>.json`, 90 days, 40 hosts a day). `engine-cef/src/shields/tally.rs` counts them per profile in `ProfileNetwork` (private and guest pages get a tally nobody reads) and `app/shields.rs` adds each profile's tally to its file every 30 seconds. Settings > Privacy > blocking shows today, 7 and 30 days, a 14-day bar chart, the most stopped hosts and Clear Report. Tests: the sums, trimming, the file, the tally |
| `f:page-read_aloud` | Read the page aloud | done (needs a run) | Page menu > Read Aloud runs `window/context_page/read_aloud.js` in the page: the selection, else the article Readability finds, else the page's text, in short pieces through the page's `speechSynthesis` in the page's language, with a bar to pause or stop (Esc too; asking again stops). Not run: whether CEF has voices; it alerts when `speechSynthesis` is missing |
| `f:ai-writing` | Rewrite in text fields | done (not run) | Right-click on words selected in a text field > Rewrite Selection with Sid sends them through the lasso path with a rewrite prompt (`sidebar/selection.rs`, `chrome/popup/native/page.rs`); the answer shows in the panel and is copied, so pasting replaces the selection |
| `b:bridge-win-linux` | Page bridge on Windows and Linux | partial (compiled on macOS only) | The renderer handler that installs `sidPageBridge` lived in `inspector`, which only macOS builds. `page_bridge.rs` now has `bridge_renderer::render_handler()`, compiled on every system (so a macOS build checks it) and chosen by `runtime/startup.rs` where Developer Tools are not embedded. Login detection, autofill suggestions, per-tab media controls and the notification wrapper reach Windows and Linux once those builds run; they were never built here |
| `f:lib-history_ai` | Ask about the browsing history in plain words | partial (not run) | `browser-core/src/history_digest.rs` picks the entries that match the question's words best plus the 25 latest, as lines of day, title and address in the person's time zone. The History page has an "Ask Sid about your history" card (`pages/settings/library.rs`) whose form reaches `BrowserWindow::ask_about_history` and the agent panel through the lasso path. The model sees titles, addresses and days, never page contents, so it finds pages by name and time, not by what they say. Tests: matching, recency, dates |
| `f:ai-history_recall` | Questions about pages visited earlier | partial | Covered by the same card. Answering from what the pages say needs an index of their text, which is a decision about what Sid stores about a person's reading |
| `f:priv-safety_check` | One-click safety check | done (not run) | `pages/settings/safety_check.rs` puts a card at the top of Settings > Privacy: ad and tracker blocking, third-party cookies, HTTPS, saved sign-ins with a weak, reused or breached password (the existing local judgement) and sites given the camera, microphone or location for good. Each row shows a tick, or the button that fixes it or leads to it; it is read from the profile's settings on the spot |
| `f:sync-profile_transfer` | Whole-profile backup and move | partial (not run) | An exported encrypted copy (format 2: AES-256-GCM and PBKDF2; a newer format is refused; syncs keep the old format 1) now carries the profile's settings, meaning preferences, site rules, search engine, start page, toolbar and downloads, and the keyboard shortcuts, besides the library (`browser-core/src/profile/transfer/settings.rs`, `desktop/src/profile_transfer.rs`). Import asks Merge or Replace, and Replace confirms with the counts. Cookies, saved passwords, cards, addresses and the Vault are left out, and the screen says why. The test that flips every scalar setting also found `performance.discard_after_hours` and `archive_after_days` missing from the commit list in `changes.rs`, so the Performance page never saved them: fixed |
| `f:lib-clear_data` | Clear data by time range | partial (not run) | `engine-cef/src/cookies.rs` walks Chromium's cookie manager and deletes the cookies created in the chosen range (last hour, 24 hours, 7 days, 4 weeks; the rule is `browser-core/src/cookies.rs`, tested), through `Operation::ClearCookies(Option<u64>)`; All time keeps the DevTools path. The HTTP cache, permissions and saved sign-ins stay All-time only, because CEF cannot remove the cache by date, and the range note says so. The visitor was compiled, not run |
| `f:priv-safe_browsing` | Dangerous-site warning | partial (not run) | Sid downloads URLhaus (malware) and OpenPhish (phishing) once a day into a hashed list on this computer (`browser-core/src/threats.rs`, `engine-cef/src/threats.rs` and `threats/feeds.rs`, `desktop/src/app/threats.rs`). `on_before_browse` stops a main-frame navigation to a listed address, never subresources, `sid:`, `about:`, `file:`, loopback or private hosts, and nothing while no list is loaded, and shows a `sid://warning` page (`desktop/src/pages/warning.rs`) with Back to safety and a per-profile, in-memory Visit this site anyway. Settings > Privacy has Warn about dangerous sites (on by default, saved, always on in private and guest windows) with a status line. Left: the Google Safe Browsing v5 provider with an API key; the feeds were never fetched here, abuse.ch may now ask for an Auth-Key for URLhaus, and the feeds' terms of use were not checked |
| `b:update-trust` | Signed updates, background check, rollback | partial (needs the release key; not run) | Releases carry `SHA256SUMS.sig`, a raw Ed25519 signature of the exact manifest made by `packaging/sign_release.py` (OpenSSL 3; `keygen`, `sign`, `verify`; CI signs when the `SID_UPDATE_SIGNING_KEY` secret exists). A build made with `SID_UPDATE_PUBLIC_KEY` (base64 of 32 bytes) refuses an update the key did not sign (`desktop/src/update/signature.rs`), and About says plainly when a build checks no signatures. An optional notify-only background check (`auto_check_updates`, off by default, once a day at most, through the profile's proxy and skipped while its relay is down; `app/updates.rs`) and a kept previous copy with Go back (macOS and Linux, `update/rollback.rs`) were added; `docs/release.md` has the procedure. Nothing takes effect until someone runs `keygen` and sets the secret and the variable; the manual check and the install download still go direct (a route that follows redirects is needed for GitHub); Windows keeps no earlier copy; the 30-minute loop, the prompts and the restart were not run |
| `f:plat-korean_ui` | Korean interface | partial (not run) | The Settings pages, the history, bookmarks and downloads pages, the agent panel and the start page show Korean when Sid's language is Korean, about 1,450 entries in `locale/ko/`. Every Settings text goes through typed helpers (`pages/settings/text.rs`: a literal is Sid's own words and goes through `locale::t`, a `String` is data and is never translated, a sentence with parts uses `phrase`); the page scripts are translated from a table of their string literals (`locale::script`), status lines by `locale::message`. A test that scans the source (`locale/coverage.rs`) and one that draws every Settings page in Korean fail when a word has no Korean, and English output was compared byte for byte before and after. The dangerous-site warning page, the list status and the read-aloud bar were wrapped in a second pass. Still English: the engine's feed-problem texts, sentences with parts that the transfer and update work builds with `format!` (the counts in the Replace prompt, "archive format N"), a few window prompts and tooltips; built-in skills and stored defaults stay English on purpose. How Korean fits and wraps in the layouts was not seen |

Checks for these rows that only a run can settle (nothing above was launched):

| Id | Manual check |
|---|---|
| `f:page-force_dark` | Turn on Settings > Appearance > Dark mode for web pages: a light page turns dark in every tab, and back again when it is off |
| `f:priv-cookie_banner` | After the lists update, open a news site that asks for cookie consent: the banner is hidden and the page still scrolls |
| `f:priv-report` | Browse two ad-heavy pages, wait 30 seconds, open Settings > Privacy: the counts grew; a private window adds nothing; Clear Report empties it |
| `f:page-read_aloud` | On an article, Page menu > Read Aloud: it speaks in the page's language, Pause and Stop work, Esc stops, a second ask stops |
| `f:ai-start_page` | Turn on Ask the agent in the start page's options; type a question, press Ask: the panel opens and runs it |
| `f:ai-writing` | Select text in a text area, right-click > Rewrite Selection with Sid: the answer shows in the panel; paste replaces the selection |
| `x:import-chromium-family` | With Brave, Arc or Dia installed, the import list names them; Arc's pinned tabs and Favorites arrive as folders |
| `f:priv-cookies3p` | A new profile starts with Block third-party cookies on; a site that needs them works after it is added to the exceptions |
| `b:bridge-win-linux` | On Windows and Linux builds: a sign-in is offered for saving, and a playing tab shows in the media list |
| `f:lib-history_ai` | On the History page ask for a page you remember by its name and roughly when: the panel lists matching pages from the history |
| `f:priv-safety_check` | Settings > Privacy starts with the safety check: turn a setting off, reload the page, press Turn on |
| `f:sync-profile_transfer` | Export an encrypted copy, import it into a second profile with Merge and with Replace: bookmarks, search engine and toolbar come across; the Replace prompt shows the counts and Cancel keeps the profile |
| `f:lib-clear_data` | Sign in to two sites, then Settings > Privacy > Clear browsing data > Last hour with Cookies ticked: only the cookies made in that hour go |
| `f:plat-korean_ui` | Set Settings > Languages > Sid's language to 한국어 and restart: Settings, History, the agent panel, the start page, the dangerous-site warning and the Read Aloud bar are Korean; look for labels that wrap badly or are cut in a narrow window |
| `b:update-trust` | After `keygen` and setting the secret and the variable, build and tag a release: About shows Update signatures as checked; remove `SHA256SUMS.sig` from a copy and the update is refused; turn on Check for updates automatically and a newer release shows in About without installing; after an update Go back restarts into the kept copy |
| `f:priv-safe_browsing` | After the lists download, open an address from the URLhaus feed (not a payload URL): the warning page shows; Back to safety returns; Visit this site anyway goes on and Back shows the warning again; the status line names a feed that cannot be fetched |

Not closed by this pass, by what each needs (the reasons are in the checklist's notes):

- A certificate or key: `b:sign-mac`, `f:ai-connected_apps`.
- A license: `f:perf-proprietary_codecs`.
- A server: `f:priv-email_alias`, `b:crash`, `f:sync-account`, `f:sync-send_tab`, `f:sync-e2ee`, `f:priv-ip_protect`.
- Not required, as the owner said on 2026-12-06 (marked skip in the checklist): `f:cust-own_addons` (an add-on store) and `f:priv-vpn`.
- Another machine: `b:win-linux-run`, `b:mobile`, `f:sys-dock`, `f:sys-keychain`, `f:sys-background`, `f:sys-share`.
- A change of structure first, meaning tabs in CEF's Chrome runtime style, a native drag source or GPUI accessibility: `b:ext-arch`, `f:cust-ext_pin`, `f:cust-ext_manage`, `f:cust-cws`, `f:fill-third_party`, `f:lib-download_drag`, `f:a11y-screen_reader`.
- What CEF cannot do: `f:priv-fingerprint`, `f:a11y-live_caption`.
- A run of the app, which these sessions do not do: `b:never-run` and `f:ai-voice`, `f:fill-passkeys`, `f:dev-webdriver`, `f:sys-notifications`, `f:perf-energy`, `f:page-pip`, `f:sys-media_keys`, `f:dev-builtin_pages`, `f:page-pdf_edit`, `f:ai-parallel`, `f:dev-responsive`, `f:sys-capture_hide`.
- A decision: `f:plat-opensource` (copyright holder, and whether to publish), `f:page-web_apps`, `f:ai-schedules` (who approves a run with nobody there), `f:page-annotate`, `f:ai-record_replay`, `f:cust-gestures` (macOS fires the context menu when the right button goes down, so a page cannot tell a gesture from a menu), `f:priv-tor` (a Tor window without Tor Browser's protections would mislead).
- Not attempted, nothing blocks it: `f:perf-limits`, `f:lib-collections`.

## Documentation fixes

| Item | Status | Notes |
|---|---|---|
| System integration Sid score 45 → 55, as README.md | done | `features/14-system-integration.md` |
| `sys.keychain` missing from partial basics (32 → 33) | done | `sid-gaps.md`, guide README |

## Suggested order

| # | Item | Status | Notes |
|---|---|---|---|
| 1 | Translation must not bypass the profile proxy | done | `app/proxy/route.rs`: relay port per profile, `socks5h`, refused while the relay is down; private windows of a proxied profile now count as proxied. Unit tests: route choice, agent config, a request reaching a stub relay by name. Manual: translate a page in a proxied profile and watch the relay |
| 2 | Link opening behavior | done | Before this branch (2026-12-04) |
| 3 | Login and payment popups keep `window.opener` | done (macOS) | `engine-cef/src/popups.rs`, `browser-core/src/tabs/popups.rs`, `desktop/src/window/page_popups.rs`. Windows and Linux keep the old behavior: their hosts need an `adopt` that could not be compiled here. Tests: tab placement and ids, engine bookkeeping, which addresses keep the opener. Manual: an OAuth popup (e.g. sign in with Google on a test site), `window.close()` in a popup closes only its tab |
| 4 | Save tabs often, restore after a crash | done | Before this branch (2026-12-04) |
| 5 | First-run demo data, 200-entry history cap | done | Demo tabs and bookmarks only with `SID_DEMO=1`. History: 10,000 pages in `history.jsonl` (append per visit, whole rewrite on clear/edit/merge or at twice the limit), page grouped by day. Tests: append vs rewrite, migration from `browser.json`, limit, day grouping. Manual: first run with an empty data dir; history page after a day change |
| 6 | Shortcuts shown but not bound; hard reload, ⌘1–9, back/forward list | done | `keymap.rs`, `window/shortcuts.rs`, `window/navigation_lists.rs`, page key handler. View source is ⌥⌘U on macOS (⌘U underlines in editors). Tests: page key mapping, tab places, list parsing. Manual: each shortcut with focus in the page and in the address bar; long press on Back |
| 7 | Address bar suggestions | done | Before this branch (2026-12-04) |
| 8 | Download pause/resume/cancel and warnings | done except drag-out | `engine-cef/src/downloads/controls.rs`, `browser-core/src/download_safety.rs`, `desktop/src/window/downloads.rs`. Tests: which files are asked about, page button parsing. Manual: pause/resume/cancel/retry a large download; download an .exe/.dmg and an http:// file and answer Keep and Discard |
| 9 | Password save and generate flow | done (save, update, generate) | Page bridge `login`/`newpassword` events, `window/sign_in_bar.rs`, `private_data/strong_password.rs`, `automation/new_password.js`. Tests: event parsing and redaction, latest sign-in wins, save/update choice, generator. Manual: sign in on an HTTPS test site (save, update, never); a sign-up form (Use Strong Password, then sign in) |
| 10 | Updates, signing, safe browsing | partial | In-app update and release archives done (2026-12-04, not run against a published release): `desktop/src/update.rs`, `update/helper.rs` and `packaging/build.py`; see [Completed](sid-gaps.md#completed). Prepared opt-in Developer ID signing and notarization in `packaging/macos/bundle.py` (syntax-checked only). Still needs: a Developer ID Application certificate and notary credentials for signing; an update-signing key pair, so an update is verified beyond the release's `SHA256SUMS`, and a decision on background checks (they would go through the profile proxy); a Safe Browsing API key or list supplier |
| 11 | AI off switch and permission modes | done | `ai_off` preference and `BrowserWindow::uses_ai`, `pages/settings/ai_features.rs`, `window/ai_switch.rs`; `AgentSettings.read_only` enforced in `sidebar/agent/browser/actions.rs`. Tests: permission words, read-only action list. Manual: turn AI off with the panel open and a run going; Read only on a form |
| 12 | Korean UI | partial | Menus, context menus, every bar, download questions, the settings navigation and page titles and the panel header (`locale.rs`, `locale/ko.rs`, Settings > Languages > Sid’s language). Left: the settings pages' rows and descriptions (several hundred strings), the agent's messages, the start page. Manual: set 한국어, restart, check the menus, bars and settings navigation |
| 13 | Parallel agents and external control | partial | External control done (2026-12-05, compiled, not run): the `sid` page commands and `sid mcp`, with an approval per program and a bar while one is connected (`docs/external-control.md`); the remote debugging port stays opt-in. Parallel panel runs stay blocked: a hidden windowed page may stop painting, which needs a real run to check |

## Screens that are not wired up

| Item | Status | Notes |
|---|---|---|
| sid:// pages that show only "A live panel is unavailable in this build" | done (hidden) | They say Sid has no page for the address and link to System information |
| Help and credits pages of a few static lines | done | Credits name licenses; Show reveals the shipped license files |
| Camera/Microphone "System default" rows with no control | done | Open the system privacy settings (macOS, Windows) |
| Settings search terms for features that do not exist | done | Removed; new features added |
| ⌘P and ⌘U menu labels with no binding | done | Suggested 6 |
| ⇧⌘D, ⇧⌘B and ⇧Esc menu labels with no binding | done | Suggested 6 |
| Bookmark "Rename…" always disabled | done (hidden) | Removed from the bar's own menu |
| Full Agent microphone button outside the demo | done (hidden) | Demo only |
| Full Agent "Sound" toggle that nothing reads | done (hidden) | Removed |
| Full Agent "Today" panel empty outside the demo | done (hidden) | Demo only; real data would need a calendar source |
| "Show demo" missions and memories are fixed fake data | done (hidden) | Offered only with `SID_DEMO=1` |

## Missing basics (17)

| Feature | Status | Notes |
|---|---|---|
| Updates itself | done (when asked) | Suggested 10: Settings > About installs a newer release after checking it against `SHA256SUMS`. No background checks and no signature check yet. Manual: install from a published release |
| Interface in Korean | partial | Suggested 12. Added this pass: settings navigation and page titles, the panel header, every new bar and menu item. Left: the settings pages' rows and descriptions (several hundred strings in `pages/settings/*.rs`), the agent's own messages, the start page |
| Back/forward history list | done | Suggested 6 |
| Hard reload | done | Suggested 6 |
| Copy link to highlighted text | done | `browser-core/src/text_fragment.rs`, selection menu. Manual: copy and open the link |
| Install a site as an app | blocked | CEF's Alloy runtime has no PWA install. Needs a design decision (a small app shim per site that opens Sid in a window without tabs) and a run to check the shim launches and is allowed by Gatekeeper |
| Block or limit autoplay | done | Runtime preference → `autoplay-policy=user-gesture-required` at launch. Manual: a page that autoplays, before and after |
| Dangerous download warnings | done | Suggested 8 |
| Drag a finished download into other apps | blocked | GPUI 0.2.2 cannot drag files out to other apps. Needs an AppKit drag source (NSDraggingSource) for the downloads list and a run to verify |
| Suggest strong passwords | done | Suggested 9 |
| Breach / weak password alerts | done | Pwned Passwords range API with `Add-Padding`, grouped by prefix, via `AppRoute` (refused while a profile's relay is down); found hashes kept in memory and turned into warnings in `summaries()`. Tests: hash format, padding lines. Manual: save a sign-in with password `password1`, Check, see it marked |
| Safe browsing | blocked | Suggested 10: needs an API key or list supplier |
| Own add-on store | blocked | A store is a service and an ecosystem (hosting, review, signing), not something code in Sid can provide |
| Pin extension buttons to the toolbar | blocked | Extensions run in CEF's separate Chrome-style window; the Alloy pages Sid hosts have no extension action or management API. Needs moving tabs to CEF's Chrome runtime style (an architecture change) and a run |
| Remote debugging protocol | done | `SID_REMOTE_DEBUGGING_PORT`, loopback only, shown in System information. Manual: `chrome://inspect` from Chrome |
| WebDriver / BiDi | blocked | No bundled driver. chromedriver should attach to a running Sid through `SID_REMOTE_DEBUGGING_PORT` with `goog:chromeOptions.debuggerAddress`; that needs a run to confirm, and shipping a driver needs a chromedriver build matching CEF 156 |
| H.264/AAC and DRM | blocked | Needs a CEF build with proprietary codecs (patent licensing) and a Widevine CDM agreement with Google; the minimal CEF distribution has neither |

## Partial basics (33)

| Feature | Status | Notes |
|---|---|---|
| Windows desktop app | partial | `packaging/build.py` writes `SID-windows-<arch>.zip` with a `.sid-package` marker and `SHA256SUMS` (see [Completed](sid-gaps.md#completed)). Windows-only code still cannot be compiled or run here (ring needs MSVC headers): needs a Windows machine or a Windows CI runner, and a run |
| Linux desktop app | partial | `packaging/build.py` writes `SID-linux-<arch>.tar.gz` with the CEF runtime, a marker and `SHA256SUMS`. Needs a Linux machine to build and run; the offscreen rendering path, keyboard layouts, IME, accessibility and Chromium's sandbox setup are unverified |
| iOS/iPadOS app | done (not run) | One universal target with bookmarks and visit history (remove, clear) from `mobile-bridge`'s `MobileLibrary`; type-checked against the simulator SDK, not run in a simulator. No AI on mobile. See [Completed](sid-gaps.md#completed) |
| Android app | done (not compiled) | The same library in `LibrarySheet.kt`; the Kotlin code was not compiled, because no JDK or Android SDK is installed. No AI on mobile. Needs an Android SDK build and an emulator or device run |
| Site info panel: certificate | done | Connection line, certificate subject, issuer and dates from CEF's SSL status (`engine-cef/src/runtime/security.rs`, `chrome/popup/menus.rs`). Content-status flags are read as a bit mask (the binding's enum cannot hold both). Tests: time conversion, mixed-content flags, panel lines. Manual: open the panel on an HTTPS page, an HTTP page and a page with HTTP images |
| Translate selected text | done | Selection menu, proxy-aware (`window/translation/selection.rs`) |
| Save page to disk | done | Save Page as Single File… (MHTML, `window/save_page.rs`). Manual: save and reopen a page |
| Context menus: media items, spelling suggestions | done | Media state from CEF's context menu flags (`PageMedia`), actions run in an isolated world with a user gesture (play and picture-in-picture need one) only for these. Media inside a cross-origin frame gets the address items only. Manual: right-click a video and an audio element; try each item |
| Bookmark folders: nesting | done | `Bookmark::Folder` gains `folders` (serde default, so older profiles read as before); `bookmark_tree.rs` finds folders by path and adds, renames, removes and moves; the WebDAV merge merges folders inside by title. Tests: paths, add/rename/remove, moves across levels, edits, HTML export nesting, side panel listing. Manual: make Work › Projects, add a bookmark there from the manager, open the Work folder on the bar |
| Bookmark manager: tree, edit, move | done | Forms post `bookmark-folder-add/rename/delete`, `bookmark-edit` and `bookmark-move` with folder paths (`1/0`) and places (`t:3`, `f:1/0:2`); `window/bookmark_folders.rs` applies them and says when the bookmarks changed meanwhile. Test: form parsing. Manual: each form once, then reopen the page |
| Bookmark HTML export | done | Export in `bookmark_html.rs` (nesting kept); import readers now build folder trees (Chrome's roots, Safari's bar and menu, Firefox's fixed folders by GUID, HTML `<H3>`/`<DL>`), merged by `Profile::import_browser_data` without duplicates. Tests: nested HTML, Firefox places, import merge. Manual: import a Chrome profile with nested folders, export, import the HTML into another browser |
| History grouped by day, more than 200 | done | Same as suggested 5 |
| Clear cookies and cache by time range | blocked | CEF exposes no time-ranged removal of cookies or cache: Chromium's BrowsingDataRemover is not in CEF's API, and DevTools clears all of it or by origin |
| Download pause/resume/cancel/retry, open item | done | Suggested 8 |
| Account sync | blocked | Needs a sync server (accounts, end-to-end encryption, storage). The manual WebDAV merge exists |
| Import passwords, cookies, Firefox | done (no cookies) | Firefox profiles (places.sqlite) on macOS, Windows and Linux; databases copied with their WAL before reading (Firefox and Chrome lock theirs); passwords by CSV. Cookies left: Chrome's are encrypted with a Keychain key and Safari's sit in its sandbox, and a profile's cookie store is CEF's, which the importer does not reach. Tests: Firefox bookmarks and history, a locked database, profile names. Manual: import a Firefox profile with Firefox open |
| Export HTML/CSV, passwords | done | Bookmarks HTML and passwords CSV (after the owner check), as above |
| Offer to save passwords | done | Save/update bar and suggestions when a sign-in field gets focus (same bar as addresses). Manual: sign in, sign out, focus the user field |
| View / export saved passwords | done | Copy Password and Show per sign-in and Export… ask for Touch ID or the Mac password first (`private_data/presence.rs`; Windows and Linux refuse, having no check yet); CSV in Chrome's columns, written 0600; Import… reads other browsers' CSV by header names and keeps saved sign-ins. Tests: CSV quoting and round trip, other browsers' columns, skipped rows, file permissions. Manual: copy, show and export with Touch ID; import a Chrome and a Firefox CSV |
| Address autofill suggestions | done | Page bridge `fillfield` event (kind of field only, once a page, HTTPS, origin from the frame) → `window/settings/private_data/fill_bar.rs` bar with up to three fitting entries; fills the focused form through the existing isolated-world fill. Not Now holds until the tab leaves the site. Tests: event parsing, which entries fit. Manual: focus an address form's name field on an HTTPS test page |
| Payment card autofill | done | Same bar as addresses; cards still need Touch ID or the Mac password. Manual: focus a card number field on an HTTPS test checkout |
| HTTPS-first fallback and warning | done | `scheme/https.rs` keeps the window's policy and the sites let through over HTTP; the page's request handler records the upgrade and the load handler sends `HttpsUnavailable` when the upgraded load fails; `window/https_fallback.rs` shows the bar. Tests: upgrade rules, exceptions, fallback only for the upgraded address. Manual: with Always use HTTPS on, open `http://http.badssl.com/` (no HTTPS) and continue; open a site with HTTPS and see no bar |
| Manage extensions in the browser | blocked | Extensions run in CEF's separate Chrome-style window; the Alloy pages Sid hosts have no extension action or management API. Needs moving tabs to CEF's Chrome runtime style (an architecture change) and a run |
| Choose toolbar buttons | done | `ToolbarButtons` in the profile's preferences (committed by `apply_changes`); the toolbar builds its round buttons from one list for both layout width and drawing, which also fixes the width of a non-private window with AI off (one button short before). Test: older profiles keep their buttons. Manual: turn each button on and off, with the window narrow |
| AI off switch | done | Suggested 11 |
| sid:// diagnostic pages | blocked | Unavailable ones say so and link to System information. Routing Chromium's own WebUI (chrome://gpu, net-internals…) needs a run to see which pages the CEF build serves |
| Spelling suggestions | done | Suggestions and Add to Dictionary in the field menu |
| Reduced motion in native UI | done | `chrome/motion.rs`: a global read from `NSWorkspace.accessibilityDisplayShouldReduceMotion` at launch and each window activation, or the app-wide `reduce_motion` runtime preference; `Reveal::sample` (sidebar, tab transitions) jumps to the end and the start page uses Still. Spinners and fades are kept. Test: a reveal mid-way vs reduced. Manual: turn on System Settings > Accessibility > Display > Reduce motion, toggle the agent panel and open tabs |
| Dock menu / Windows jump list | blocked | Windows-only code: cannot be compiled or run here (ring needs MSVC headers). Needs a Windows machine or a Windows CI runner, and a run. The macOS Dock menu exists |
| Share sheet on Windows | blocked | Windows-only code: cannot be compiled or run here (ring needs MSVC headers). Needs a Windows machine or a Windows CI runner, and a run |
| OS keychain / Windows Hello | blocked | Windows-only code: cannot be compiled or run here (ring needs MSVC headers). Needs a Windows machine or a Windows CI runner, and a run. macOS Keychain and Touch ID are used |
| Keep running after the last window closes | blocked | The Windows and Linux paths cannot be compiled or run here; macOS has it |
| Managed policies | done | Policy fields and `apply_profile`/`apply_web` in browser-core, `UrlFilter` for Chrome's URLBlocklist patterns, engine-cef `policy.rs` (set once at launch: blocked navigations stopped in `on_before_browse` and reported as `EngineEvent::Blocked`, web settings forced in `set_web_preferences`, DevTools refused), desktop read sites (AI, save/fill passwords, autofill, home). Tests: pattern forms, allow exceptions, Chrome names from JSON, overrides. Manual: deploy a plist with URLBlocklist and PasswordManagerEnabled=false; open a blocked site and its allowed subdomain |

## Available in sid-browser, missing or partial in Sid (14)

| Feature | Status | Notes |
|---|---|---|
| Visual search on an image | done | Search Image with Google Lens |
| Media controls across tabs | done | The page bridge's media reports are kept per tab (`media_tabs`, dropped on navigation and close); `Popup::Media` lists them and runs the bridge's play/pause verbs. Manual: play audio in two tabs, pause one from the list, go to the other |
| Per-profile user agent / fingerprint | done | `web.user_agent` and `web.time_zone` per profile (checked: printable ASCII, IANA characters); the request handler sets the `User-Agent` header on every request, and DevTools' `Emulation.setUserAgentOverride` and `setTimezoneOverride` reach each new page and every page when they change. Test: presets valid, header injection and bad zones refused. Manual: pick Firefox on Windows and a far time zone, open a what-is-my-browser page and `new Date()` in DevTools |
| Chrome Web Store extensions in normal tabs | blocked | Extensions run in CEF's separate Chrome-style window; the Alloy pages Sid hosts have no extension action or management API. Needs moving tabs to CEF's Chrome runtime style (an architecture change) and a run |
| Side panel for tools / bookmarks | done | `SideTool` on the sidebar; the chat and composer are replaced by a scrolling list while a tool is chosen. Test: bookmarks listed with their folders. Manual: open the panel, switch to each tool, open a page from each |
| Parallel agent tasks in background tabs | blocked | A panel run stops when its tab leaves the screen (`sidebar/events.rs`) because the run reads the page through screenshots, and a hidden windowed CEF page may stop painting; the Full Agent gets around this with its own background page. Running several needs that check on a real run (with the app launched, which this work did not do) and a panel that shows several transcripts |
| Image generation | done | `pictures::draw` uses `images/generations` (b64 answer, `response_format` for DALL·E) when the provider speaks OpenAI's API, OpenRouter's chat otherwise; the OpenRouter-only gate in `options.rs` is gone. Test: reading an images API answer. Manual: with an OpenAI key and gpt-image-1, ask the panel to draw a cat |
| Gmail / Calendar connectors | blocked | Needs a Google OAuth client (client ID and secret) registered for Sid and Google's verification for Gmail scopes; today the user supplies their own client through environment variables |
| Task history with steps and screenshots | done | Reads the runs folder the harness traces into (`task.md`, `NNN.json`, `NNN.marked.jpg`/`NNN.jpg`, `closing.jpg`); thumbnails are 480 px JPEG data addresses (the pages' CSP allows `img-src data:`). Run names are checked before use. Test: a sample run's list row and step page, a bad name. Manual: do a run, open the diary's link |
| Citations in answers | done | The run keeps the web addresses its tab went to (`Run::note_visit` from the window's address events); a finished run's reply gets an `Entry::Sources`, as does a picked-part answer. Test: kept once, latest last, labels. Manual: ask the panel a question that needs two pages; open a source |
| First-party CLI | done | See `docs/external-control.md`. Approval per program (the app found by walking up from the connecting process), always-visible bar with Stop, private windows out of reach, web pages only. Tests: protocol, a real socket round trip with the kernel's peer check, refusal, approvals file, element naming, CLI parsing and exit codes. Manual: the checks in that doc |
| HTTP API / MCP server | done (MCP; no HTTP API) | MCP server in `control/mcp.rs` and `tools.rs` (initialize, ping, tools/list, tools/call; closed schemas, readOnlyHint), connecting at the first call so the person is asked when the app first uses Sid. Tests: host handshake and calls, broken lines, closed schemas, calls without Sid. Manual: add the entry to an AI app and ask it to list Sid's tabs |
| Energy saver | blocked | Sid sets Chromium's battery saver; whether CEF applies it needs a run on battery power |
| Exclude window from screen capture | blocked | Linux has no API to exclude a window; on macOS 15+ ScreenCaptureKit may ignore NSWindow.sharingType, which needs a run to see |

## Other differentiators (16)

| Feature | Status | Notes |
|---|---|---|
| Capture visible area / full page | done | Page menu Capture Page / Capture Full Page → PNG in downloads (`window/page_capture.rs`). Manual: both on a long page |
| Link preview | done | Uses split view (`open_split`) and marks the new tab as the preview; the bar shows while that split is on screen. A popover over the page would need a second native page view over GPUI content, so it is beside the page instead. Manual: preview a link, keep one, close another |
| Hide page elements | done | Picker runs in an isolated world (`PageInteraction::PickElement`), hides at once and answers a selector; `SitePreferences.hidden_elements` per host (100 at most) reaches the engine with the site preferences and is added at each load by `page_styles.rs`. Tests: per-site rules, dedupe. Manual: hide a banner, reload, then Show Hidden Elements |
| Send a tab to another device | blocked | Needs a sync service between devices |
| One-time codes | done | `Login.totp` (encrypted with the record, zeroized on drop), `private_data/totp.rs` with ring's HMAC, `fillfield` kind `code` and fill.js filling the focused field. Tests: RFC 6238 SHA-1 and SHA-256 vectors, base32, imported keys. Manual: add a key from a site's 2FA setup, copy a code and compare with an authenticator app; fill a code field |
| Anti-fingerprinting | blocked | Needs engine changes (canvas, WebGL and audio noise, font lists) that the prebuilt CEF distribution does not allow |
| Delete data on exit | done | `preferences.clear_on_exit`; `app/clear_on_exit.rs` runs after `finish_shutdown` in the quit loop and deletes a fixed list of Chromium site-data entries (HSTS kept) in the profile's engine folder and containers, and `history.jsonl`. Test: what is found and removed in a sample folder, what stays. Manual: sign in to a site, turn the setting on, quit, start again: signed out, history empty |
| Masked email aliases | blocked | Needs an email relay service and accounts |
| Lock with Touch ID | done | `web.lock_private`; `window/private_lock.rs` checks `NSApp.isActive` every half second from the engine poll, hides the page views and replaces the window with an unlock screen; unlock is LocalAuthentication. Also fixed: `Profile::apply_changes` did not commit `ai_off`, `autofill.save_logins` and `autofill.never_save` (added earlier on this branch), so a window's change to them was not saved. Tests: when a window locks, commit of those fields. Manual: turn the setting on, open a private window, switch to another app, come back, unlock with Touch ID and cancel once |
| Remap keyboard shortcuts | done | `REMAPPABLE` table in browser-core with each command's default keys and keymap context; the keymap binds `NoAction` on a changed command's defaults (same context) and the new keys after; `KeyChord::parse` turns keys into page key codes so `engine-cef` keyboard handling uses the same map. Chords need Command, Control or Option (or a function key). Tests: parsing, typing never taken, every default parses, file validation. Manual: set New Tab to cmd-shift-y, relaunch, press it in the address bar and inside a page; cmd-t does nothing |
| Several tabs as agent context | done | Isolated-world `page_text.js` (title, address, first 8,000 characters) per tab, kept as `Sidebar.tab_context` and added to the next run's goal. Not unit-tested beyond compiling (the work is page reads). Manual: open two articles, select both, Use as Agent Context, ask to compare them |
| Local models | done | `AgentSettings.local_server`; `AgentHub::provider()` returns `ProviderConfig::local` (OpenAI request bodies, the server's base URL) when it is set, so every call site keeps working through the same `ProviderConfig`. Tests: address checks and endpoint. Manual: run `ollama serve`, set the server and a driving model such as `qwen2.5:7b`, ask a question |
| Voice input | blocked | Needs speech recognition (the macOS Speech framework, with a usage description in a signed build) and a run with a microphone |
| Live captions | blocked | Chromium's Live Caption needs the SODA speech model, a Chrome-only component that CEF does not ship |
| Highlight focused object | done | `web.focus_highlight`; `engine-cef/src/page_styles.rs` adds a constructed style sheet at load start (one `insertRule` per rule, so CSP on inline styles does not apply and a bad rule costs only itself). Tests: rules, quoting, per-site scope. Manual: turn it on, open a page and press Tab |
| Image descriptions | done (on request) | Isolated-world `element_box.js` finds the picture's box, `Page.captureScreenshot` takes that clip, and the lasso's ask path sends it with the prompt. Test: which boxes are captured. Manual: right-click a photo and a chart, read the descriptions |

## Needs a run to verify (8)

These depend on Chromium's own behavior inside CEF, so no unit test can settle them; each is a manual check. Unit tests already cover Sid's side where it has one (the page bridge's notification and media reports in `engine-cef/src/page_bridge.rs`).

| Feature | Status | Manual check |
|---|---|---|
| Annotate / fill / sign PDF | manual check | Open a PDF form: can you type in fields, draw or highlight, and save the filled copy? |
| Picture-in-picture | manual check | On a video site with its own PiP button (YouTube's miniplayer is not PiP), does a floating window open and stay above other apps? |
| Passkeys | manual check | On webauthn.io, register and sign in with a passkey (Touch ID, iCloud Keychain or a security key). An ad hoc signed build may lack the entitlement |
| 1Password / Bitwarden extensions | manual check | Install from the Web Store window; does the extension fill a sign-in form in a normal Sid tab? |
| Device emulation in DevTools | manual check | Inspect a page, toggle the device toolbar, pick a phone: does the page re-lay out? |
| Screen readers | manual check | With VoiceOver on: are the tab strip, toolbar, address bar and menus announced, and can you read a web page? |
| Web notifications / push | manual check | On a test page, allow notifications and call `new Notification("Hi")`: does a system notification show (Sid's bridge shows it)? Push needs a service worker test page |
| Media keys / Now Playing | manual check | Play audio, press the keyboard's play/pause key and use Control Center's Now Playing: does Sid pause and resume? |
