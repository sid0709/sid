# Prompt for a coding agent: wire Sid's server features into the apps, and close the small gaps

(Written 2026-12-06 for the owner to paste into a coding agent that works in this repository. English on purpose: the repo, code and docs are English; the owner reads Korean, so the agent's reports to the owner should be in Korean.)

If you run several agents, slice by work package (WP): agent 1 = WP1-WP3 (+WP7), agent 2 = WP4-WP6, agent 3 = WP8-WP16. Give each agent sections 0-2 and 5-6 plus its WPs.

---

## 0. Your job

You are a senior engineer on **Sid**, a Rust + GPUI desktop browser on CEF (Chromium) with iOS and Android apps. The browser works without any server; the owner decided that these server-backed features are built, in a separate repository: accounts, end-to-end encrypted sync, send-tab, email aliases, crash reports and IP protection. Their **servers and a client library are being built by other agents**; your job is the **client side**: the screens, the glue to Sid's real data, and the small remaining gaps listed below. Work through the work packages in section 3, in the order of section 4. When done (or at your time box) write the report of section 6.

## 1. Situation

**Repositories**
- Browser: `/Users/robin/Desktop/Utils/sid` (branch `feat/func-enhancement`). Crates: `browser-core` (tab/session/profile model, preferences, shared logic), `desktop` (GPUI UI and the `sid://` HTML pages), `engine-cef` (the CEF adapter), `mobile-bridge` (UniFFI for the apps), `proxy-relay`, `memory-vault`, `agent-home`, `platform-windows`, `platform-linux`; apps in `apps/ios`, `apps/android`. Read `AGENTS.md`, `docs/architecture.md`, `docs/chrome-runtime.md`, `docs/browser-comparison/progress.md` and `docs/browser-comparison/progress/*.md` first.
- Servers: `/Users/robin/Desktop/Utils/sid-server` (separate git repo, never pushed). Read its `README.md`, `docs/protocol.md`, `docs/security.md`, `docs/deploy.md` and, when they exist, `docs/alias.md`, `docs/crash.md`, `docs/relay.md`. `crates/token` defines the access token (`v1.<payload>.<ed25519 signature>`, scopes `account`, `sync`, `inbox`, `alias`, `relay`).
- The client library for the account service is `crates/account` in the browser repo (pure Rust: registration/login, key handling, a `Transport` trait, `SyncEngine` over a `SyncStore` trait, send-tab, record schemas). It was being written when this prompt was written (the server half was done and tested: 36 unit and 22 HTTP tests; the alias and relay services and the crash service were in progress/done). Check `docs/browser-comparison/progress/sync.md` and `server-services.md` and the logs in `/Users/robin/.claude/projects/-Users-robin-Desktop-Utils-sid/work/status/` (`S1.log`, `S2.log`, `M2.log`, ...) to see what exists. If `crates/account` is not ready when you reach WP1, do the work packages that do not need it first (section 4).

**Decisions of the owner (2026-12-06)**: public release, but no Apple Developer ID yet (signing must be ready to switch on, and everything must work unsigned); write code for all platforms (macOS, Windows, Linux, iOS, Android) although only macOS and iOS get tested by the owner; extensions via the Chrome runtime (done); H.264/AAC through a custom CEF build at the very end (not your job); DRM stays out; no add-on store and no VPN; the app is never launched by an agent, the owner runs it and reports.

**Other agents may still be running in this checkout** (check `git status`, `ps` and the status logs): stream M2 (iOS app: `apps/ios`, `crates/mobile-bridge`), S1 (`crates/account`, `sid-server/crates/server`), S2 (`sid-server/crates/{alias,crash,relay}`), C (`packaging/*`, `.github/workflows/*`, `docs/release.md`, `docs/cef-*.md`, `THIRD_PARTY.md`), W (`platform-*` crates, `packaging/windows|linux`, `docs/windows-linux.md`), G1 (resource limits, collections, annotations, web apps) and G2 (scheduled agent runs, record/replay, mouse gestures, Tor window). Do not edit their files except with tiny exact-match hooks; read their notes first. The owner commits the tree from their editor at arbitrary moments: **the tree must compile after every single edit**.

## 2. Ground rules

1. **Never launch Sid, a simulator or any GUI**, no CDP, no screenshots, no desktop control. Check with `cargo check`, unit tests, `rustfmt`, `clippy`, `xcodebuild build` (compile only) and by reading. The owner does the real run.
2. **No `git commit`, `push`, `stash`, `checkout`, `reset`, `clean`, `config`**. Leave every change in the working tree. Never read or print `agent.toml` (a real API key). No secrets in code, tests or logs; tests generate their own keys.
3. **Build recipe**: `export CEF_PATH=/Users/robin/sid-shell-cef/158.0.7/cef_macos_aarch64` before any cargo command that builds `desktop` or `engine-cef` (the tree is on CEF 158.0.7; another value rebuilds everything). Use `cargo ... --offline` unless you need new crates (crates.io only). Run `nice -n 19 cargo ...` when the machine is busy. Prefer `cargo check -p <crate> --tests` and `cargo test -p <crate> --lib <filter>`. Wait out "Blocking waiting for file lock". If cargo fails with "failed to read .../sid-harness-0.3.0/Cargo.toml", `target/` was deleted: run `sh /Users/robin/.claude/projects/-Users-robin-Desktop-Utils-sid/work/restore-target.sh`. If an error mentions something that clearly exists, stale artifacts from another copy are reused: `touch crates/*/src/*.rs`. `desktop` cannot be cross-checked for Windows here (`ring` needs MSVC headers); the leaf crates can (`cargo check -p platform-windows --target x86_64-pc-windows-msvc`).
4. **Shared-tree discipline**: exact-match edits only, re-read a shared file right before editing it, write new modules unwired first and wire them in with one small edit, never `cargo fmt --all` (use `rustfmt --edition 2024 <your files>`), never "tidy" files you do not need to change. A compile error in a file you did not touch is usually another agent mid-edit: wait a minute or two.
5. **Boundaries** (`AGENTS.md`): tab order, selection and restorable session state stay in `browser-core`; native handles, engine subprocesses and frame buffers stay inside the engine adapter or a leaf platform crate; keep Chromium's process sandbox.
6. **Korean UI is mandatory**: every new user-visible English literal needs Korean or `crates/desktop/src/locale/coverage.rs` and the draw-every-Settings-page test fail. Read `locale.rs`, `locale/ko.rs`, `locale/ko/settings.rs` (how tables chain) and `pages/settings/text.rs` (a literal is Sid's own words and is translated; a `String` is data and never is). Put your Korean in a NEW table file of your own, chained with one `mod` and one `.or_else` line. Use the words Korean browsers use (Chrome, Whale, Edge). Mobile: `ko.lproj/Localizable.strings` (+ `.stringsdict`) and Android `values-ko`.
7. A new preference field in `browser-core` must also go into the commit list in `crates/browser-core/src/profile/changes.rs` or it is never saved (a past bug); add a test.
8. **Settings pages** are HTML built by the helpers in `crates/desktop/src/pages/settings/controls.rs`; operations flow `pages/operations.rs` (`Operation`, `(action, value)` mapping) to a handler in `window/settings/operations.rs`. Follow existing pages (`shields.rs`, `safety_check.rs`, `extensions.rs`, `vault.rs` for forms with secrets). Secrets never travel in URLs or query strings; forms use the page's form token; clear password fields after submit; never log them.
9. **Privacy is the product**: nothing leaves the machine without the owner's consent in the UI; private and guest windows never sync, never use tokens, never index; keys and tokens live in the OS keychain (`crates/desktop/src/private_data/keychain*`, `platform-windows` credentials, `platform-linux` Secret Service), never in profile JSON.
10. Reference browser (read-only): `/Users/robin/Desktop/Utils/sid-browser` is the model for UI and logic of most features; read how it does yours. `docs/browser-comparison/features/*.md` says what each browser does.

## 3. Work packages

### WP1. Account foundation in the desktop app
Goal: a signed-in account per profile, with its UI and a background service.
- Settings > Account (`sid://settings/account`, new `pages/settings/account.rs`): server address (empty by default; build-time default from `SID_SERVER_URL`; validated https unless localhost), register, sign in, sign out, change password, recovery with the recovery key, devices list (name, platform, last seen, this device) with revoke, sign out everywhere, delete account (re-authenticate), per-collection switches (bookmarks, history, passwords, open tabs, settings, addresses, extensions, reading list), "Sync now", last sync time and last error. The recovery key is shown once (copy and "I saved it" confirmation), never stored.
- A service (`app/account.rs` or `services/`): a background worker on the same pattern as `app/shields.rs`, `app/threats.rs`, `app/updates.rs`; holds the `Account`/`SyncEngine` from `crates/account`, tokens and the account key in the keychain keyed by profile id, zeroized in memory; exposes a snapshot to pages (`PageSnapshot`) and operations (`account-register`, `account-login`, `account-logout`, ...). Error mapping with friendly Korean/English messages (wrong credentials stay uniform, locked out with retry time, offline, unsupported server version, quota).
- Policy: `engine-cef/src/policy.rs` and `browser-core/src/preferences/policy.rs` get a switch to disable sync/account features; guest and private windows are excluded.
- Tests: the state machine and error mapping with a fake `Transport`; the settings page drawn in English and Korean.
Done when: compiles, tests pass, page renders in both languages, manual checks listed.

### WP2. Sync adapters: Sid's real data to and from records
Goal: bookmarks, history, passwords, addresses, settings, open tabs, extensions and reading list sync through `SyncStore`.
- Implement the adapter(s) in a new crate `crates/profile-sync` (testable without GPUI) or a desktop module; map the record schemas in `crates/account` to `browser-core` types. Bookmarks need stable ids and modified times: add them with `serde(default)` to the profile model (and `changes.rs`), keep tombstones, per-profile sync state (cursors, pending queue, id map) in its own file in the profile folder.
- Rules: passwords only when the owner switches them on, with a clear warning; never sync cards; settings only through an explicit allowlist in code with a test that new preference fields are NOT synced by default (never: proxy settings, API keys, local paths, server addresses, account state); history only title, address and time, deduplicated, size-capped, excluding private windows and excluded sites; open tabs replaced as a whole per device and debounced; extensions as ids only ("install on this device" list, no auto-install).
- Applying remote changes must not echo back (origin flag), must merge tree moves and deletes sensibly (tombstones, folder moves), and must never silently overwrite a changed password (keep both, mark the older).
- Scheduling: initial full sync after sign-in; periodic pulls; nudges from the SSE stream; debounced pushes on local change; on window focus; offline queue and backoff; all off the UI thread.
- Tests: adapter round trips, the conflict cases (two devices edit, delete vs edit, replay), echo prevention, the allowlist test; an end-to-end test against the real server in `sid-server` if you can run it (a dev-only test that spawns the built `sid-server` on an ephemeral port with a temp SQLite; skip it when the binary is absent).

### WP3. Tabs from other devices and send-tab
- "Tabs from other devices": a section in tab search / the new-tab page / the sidebar (decide by reading how the vertical-tab sidebar and `sid://` pages are built; keep it consistent with Chrome and Edge) listing each remote device with its windows and tabs; click opens in a new tab; "open all".
- "Send to <device>": in the page, link and tab context menus and the share menu (`chrome/popup/native/*`, `window/tab_context.rs`); with no other device the entry explains how to add one.
- Receiving: inbox via the SSE stream or long-poll through the `SyncEngine`; a native notification (look at the existing notification code) plus an in-app toast ("Open" / "Dismiss"), a badge on the account button, acknowledge (delete from the inbox) after the owner acts, a "received tabs" list for seven days.
- Safety: only http and https addresses are opened (no `javascript:`, `file:`, `data:` from a remote device); never auto-open; show the host; rate-limit toasts.
- Tests: address validation, notification text, ordering, expiry. Korean strings.

### WP4. Email aliases
- Read `sid-server/docs/alias.md` (and `crates/alias`) for the API; add a small client (`services/alias.rs`) with the same `Transport` and an access token of scope `alias`.
- Settings (Privacy or Account): real-address verification state (resend), the list (alias, label, site, created, forwarded count, on/off switch, copy, delete), create with an optional label, limits and errors, "forwarding to <masked address>".
- Autofill: `crates/engine-cef/src/page_bridge.js` and `page_bridge.rs` already detect login forms and show autofill suggestions: on email fields add the suggestion "Create a new email alias for <host>" (only signed in, alias service configured, not private/guest); choosing it creates an alias labelled with the host, fills it and offers to save it with the password entry; also a context-menu item on email fields. Study how the existing suggestions are drawn and how the one-way bridge reports to Rust before adding a message.
- Honest privacy text: mail is forwarded through Sid's server, which sees it in transit.
- Tests: request building, label sanitising, UI state, bridge message parsing. Korean strings.

### WP5. Crash reports with consent
- There is no crash-reporter code yet. Research CEF 158's crash reporting (CEF wiki "Crash Reporting", `include/cef_crash_util.h`: `CefCrashReportingEnabled`, `CefSetCrashKeyValue`, `crash_reporter.cfg` and where it must be placed per OS, Crashpad on macOS/Windows and Breakpad/Crashpad on Linux).
- Consent: off by default. On the launch after a crash ask "Sid quit unexpectedly. Send a crash report?" (Send / Don't send / Always / Never, with "What is sent": a minidump that can contain fragments of memory, product and OS version; never page addresses), plus Settings > Privacy > Crash reports (switch, pending reports list with delete, "send pending now"). Private windows must never put addresses in crash keys.
- Implementation guidance: CEF uploads automatically when the config enables it, which cannot ask first. The robust design is: record dumps locally, keep uploads disabled, and let Sid's own uploader read the Crashpad database (`.../Crash Reports/pending/*.dmp` in the user-data directory) and POST it after consent to the ingest endpoint of `sid-server/crates/crash` (read `docs/crash.md`: multipart `upload_file_minidump` plus annotations, public ingest key, size limit), with retries and deletion after success. Ingest URL and key come from build-time defaults (`SID_CRASH_URL`, `SID_CRASH_KEY`) and an advanced setting.
- Packaging hooks (`crash_reporter.cfg` in the app bundle, plist entries): stream C owns `packaging/*`: add your pieces as new template files plus a one-line hook, or leave a precise note in your report.
- Tests: report discovery, the consent state machine, multipart request building, retry and deletion; a fake-server test.

### WP6. IP protection mode
- Read `sid-server/docs/relay.md`: an authenticated forward proxy (HTTP `CONNECT`, `Proxy-Authorization: Bearer <access token with scope relay>`, SSRF-safe, a single hop sees both the client address and the destination).
- Client: `crates/proxy-relay` already runs a loopback SOCKS5 server per proxied profile and carries connections to the provider (Chromium cannot log in to SOCKS5). Add an upstream kind for Sid's relay that opens TLS to the relay host and sends `CONNECT` with the bearer token; refresh tokens through the account service before expiry (15-minute tokens: refresh a minute early; on 407 refresh once and retry).
- Modes (Settings > Privacy > IP protection, requires sign-in): Off; Trackers only (route connections to known tracker hosts through the relay and everything else directly; the split decision is made in the local relay from the SOCKS hostname, so no PAC and no DNS leak: hostnames are resolved by whoever carries the connection; the host set comes from the shields lists the engine already downloads); All traffic of this profile. Failure policy: closed for All traffic, open for Trackers only, as a visible option. It conflicts with a user-configured profile proxy: allow only one and say why.
- Honest text about what the operator can see; status (connected, token state, bytes) and errors in the page.
- Tests: routing decision by host, token refresh timing, 407 handling, config persistence. Korean strings.

### WP7. Mobile: accounts, sync and send-tab (iOS and Android)
- Prerequisite: stream M2 finished the iOS app on the new bridge (`docs/browser-comparison/progress/mobile-ios.md`, `apps/ios/README.md`); the Android app was rewritten earlier. `crates/mobile-bridge` has a `sync` feature seam (`src/sync.rs`) that stays off.
- Rust: wrap `crates/account` for UniFFI (simple types, foreign `Transport` trait so Swift/Kotlin supply URLSession/OkHttp, which sidesteps TLS roots and proxy handling on mobile); keep the exported interface backwards compatible with the generated bindings or regenerate and port both apps.
- iOS (SwiftUI): account screens, a sync loop (foreground timer, `BGAppRefreshTask`, SSE through `URLSession` bytes), Keychain storage for tokens and the account key, "Tabs from your other devices", "Send to device" in the share sheet and long-press menu, received-tab local notifications (APNs push is server-config only: polling while foreground), Korean strings. Build with `apps/ios/prepare.sh` then `xcodebuild ... build` (compile only).
- Android (Compose): the same screens, WorkManager periodic sync, Keystore-backed storage, OkHttp transport, a notification channel, Korean `values-ko`. It cannot be compiled here: use stable APIs, review twice, add JVM tests where Gradle could run them.

### WP8. Drag a finished download out of the app
- The downloads page is HTML (`crates/desktop/src/pages/settings/downloads.rs`) with buttons handled in `crates/desktop/src/window/downloads.rs`. Goal: drag a completed download's row into Finder, the desktop, Mail and other apps.
- First try the cheapest thing that works in Chromium (`draggable` rows with the `DownloadURL` data type does not cover local files: verify); otherwise start a native drag: macOS `NSDraggingSession` with a file URL pasteboard item (and the file icon as drag image) started from a message of the page; Windows `DoDragDrop` with `CF_HDROP` in `platform-windows`; Linux only if cheap. Validate that the dragged path is the recorded download path and still exists; never accept a path from the page.
- Native code lives in an adapter or leaf crate (`AGENTS.md`). Tests: path validation; manual checks.

### WP9. Voice input
- A microphone button in the agent composer (`crates/desktop/src/sidebar/agent/*`, see `talk.rs`) and optionally the address bar: toggle or hold to talk, text appears in the field.
- macOS: Speech framework (`SFSpeechRecognizer`, on-device when available) with `AVAudioEngine` capture; Info.plist keys `NSMicrophoneUsageDescription` and `NSSpeechRecognitionUsageDescription` (packaging is stream C's: leave a precise note or a template hook); permission flow; recognition language follows Sid's language. Windows: WinRT `SpeechRecognizer` in `platform-windows`. Linux: hide the button. Do not use the Web Speech API (CEF has no Google speech service).
- Tests: pure parts (state machine, language mapping); manual checks. Korean strings.

### WP10. WebDriver bundle
- Goal (`f:dev-webdriver`): Selenium/WebDriver users can drive Sid. Sid already has a loopback remote-debugging port setting (`crates/browser-core/src/preferences/runtime.rs`, `SID_REMOTE_DEBUGGING_PORT`).
- Add a script `packaging/webdriver.py` (new file; C owns the other packaging files) that fetches the chromedriver of Chrome for Testing matching Chromium 158 (check the exact version available), verifies it against a pinned `packaging/webdriver.lock.json` (sha256 you compute and commit), and a documented way to ship it next to the app; a short guide `docs/webdriver.md` (Selenium `debuggerAddress`, Playwright `connectOverCDP`, Puppeteer `connect`), a visible banner while the port is on, loopback only, random port, off by default.
- Tests: lock verification, version matching, command building.

### WP11. Parallel agent runs
- Today one agent task runs per window and stops when the active tab changes. Goal: several concurrent runs (default maximum 3), each owning a background tab, with a "Runs" panel (title, state: running / waiting for approval / done / failed, current step, elapsed; pause, cancel, open its tab; finished runs are kept).
- Engine: background pages must keep laying out and painting: renderer-backgrounding and occlusion switches (`--disable-renderer-backgrounding`, `--disable-backgrounding-occluded-windows`, `--disable-background-timer-throttling`), `WasHidden(false)`; on macOS pages are Chrome-style child windows (`docs/chrome-runtime.md`): keep them ordered in but covered, not `orderOut`. Verify what you can through unit-testable abstractions and list manual checks.
- Agent side: `TabBrowser` per tab; the harness must drive a non-active tab (route input to that tab's page host); read `crates/agent-home`, `sidebar/agent/*`, `engine-cef/src/automation.rs`. Stream G2 builds scheduled runs that need the same parallelism: read `docs/browser-comparison/progress/G2.md` and expose one `RunManager` both use.

### WP12. User-agent presets and memory-evicted renderers
- `USER_AGENTS` in `crates/browser-core/src/preferences.rs:233` carry Chrome 156: move them to Chrome/158.0.0.0. The privacy page finds the selected preset by exact string (`identity()` in `crates/desktop/src/pages/settings/privacy.rs:261`): make the match ignore the Chrome major (normalise `Chrome/<n>.0.0.0` before comparing) and, on load, move a stored string that equals an old preset to the new one. Tests for both.
- CEF 158 adds `TerminationStatus::EVICTED_FOR_MEMORY`; `on_render_process_terminated` in `crates/engine-cef/src/client/navigation.rs:70` ignores the status and the tab shows the crash page. Classify the status in a pure function, report it to the desktop as a distinct reason, show "This tab was unloaded to save memory" with Reload (auto-reload when the tab is activated), keep real crashes on the crash page. Tests for the classifier.

### WP13. Google Safe Browsing as a second source
- The dangerous-site warning today uses two free feeds (URLhaus, OpenPhish; `crates/browser-core/src/threats.rs`, `crates/engine-cef/src/threats.rs`, `threats/feeds.rs`). Add an optional provider with the owner's own API key (Settings > Privacy > Dangerous-site warning: "Also use Google Safe Browsing", key field stored in the keychain, never in the profile, never synced). Read the CURRENT official docs of Safe Browsing API v5 (hash lists and `hashes.search` with hash prefixes: only prefixes leave the machine) and decide, with the terms in hand, whether the Safe Browsing API (non-commercial) or the Web Risk API (commercial) fits a public product: document the decision in `docs/` and implement the one that fits, behind a provider trait so both feeds and Google can coexist. Local cache, backoff, a clear privacy sentence, tests with a fake server.

### WP14. Clear cache by time range
- CEF cannot clear the HTTP cache by date, so today only cookies are cleared by range. Make any range clear the whole HTTP cache (it is disposable; say so on screen), keep the cookie range logic as it is, and add an "Advanced" link that opens Chromium's own dialog (`chrome://settings/clearBrowserData`, reachable now that pages are Chrome-style: verify it opens, else omit the link). Tests and Korean strings.

### WP15. Ask about the text of pages I visited
- `crates/browser-core/src/history_digest.rs` answers questions from titles, addresses and times only. Add an opt-in local full-text index: Settings > History: "Let Sid search the text of pages I visit" (default off): after a page has been open about 10 seconds, extract readable text with the Readability script already shipped for reading mode (`window/context_page.rs`), cap it (about 50 KB per page, total size cap, retention days), store it in SQLite FTS5 in the profile folder (rusqlite is already a dependency of `memory-vault`), excluded for private windows and excluded sites, with "Pause", "Clear index" and a size readout; never synced. `history_digest` gets BM25-ranked snippets for the question; the agent prompt stays short. Tests: indexing, ranking, retention, exclusions. Korean strings.

### WP16. Korean leftovers
- Find the English that remains in Korean mode and translate it: the engine's feed-problem sentences (`engine-cef/src/threats/feeds.rs`: return structured problem codes and format them in `desktop` with `locale::phrase`); sentences built with `format!` (the Replace prompt counts and "archive format N" in `profile_transfer*`); window prompts (`PromptLevel` dialogs), tooltips, native menu items; and every new string other agents added since (run `cargo test -p desktop --lib locale` and the draw-every-page test after pulling in their work). Add a small script that lists literal candidates which bypass `t(`.

## 4. Order, dependencies, time boxes

1. **Quick and independent first (about 2 hours total):** WP12, WP14, WP16 (first pass), WP8.
2. **Needs `crates/account` and `sid-server` (check they exist and the protocol doc is final):** WP1 -> WP2 -> WP3 (about 5 hours); then WP4, WP5, WP6 (about 4 hours, need S2's services and docs).
3. **After stream M2 reports:** WP7 (about 3 hours).
4. **Then:** WP9, WP10, WP11, WP13, WP15 (about 6 hours), and the final pass of WP16.
Each WP is finished (code, tests, Korean, docs, manual checks) before the next starts. If you must stop, stop between WPs, with the tree compiling.

## 5. Definition of done (every WP)
- Compiles for `browser-core`, `engine-cef`, `desktop`, `mobile-bridge` (and the other crates you touched) with tests: `cargo check -p ... --tests` with no warnings; `cargo test -p <crate> --lib` passes for what you touched; `cargo clippy` clean for your files (three old warnings exist in `desktop/src/app.rs` and `sidebar/words.rs`: leave them); `rustfmt --edition 2024` on your files.
- Korean coverage tests pass (`cargo test -p desktop --lib locale`, the draw-every-page test).
- A new preference field has its `changes.rs` entry and a test.
- Docs: one file `docs/browser-comparison/progress/server-wiring.md` (and `small-gaps.md`): a table `id | name | status (done / partial (not run) / blocked) | what changed and how | what is left`, then numbered manual checks for the owner's run, per WP.
- Nothing launched, nothing committed, no secrets.

## 6. Final report (to the owner, in Korean, at most 60 lines)
Per WP: done / partial / blocked; files and crates changed; tests added and results; what is unverified (everything at run time); decisions you made when you could not ask; what the owner must check first in the app; open questions. Say plainly what you did NOT do.
