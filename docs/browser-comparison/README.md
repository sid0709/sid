# Browser comparison guide

Sid compared with sid-browser, Chrome, Edge, Safari, Firefox, Brave and Aside across 203 features. Snapshot of 2026-12-04: Sid judged at commit `3805e53`, with the tabs, address bar and system integration rows updated for that day's work, the rows the `feat/gap-closing` branch changed judged again on its code (see [progress](progress.md)), the platform and mobile rows judged again for the self-update, release archive and mobile library work (see [sid-gaps](sid-gaps.md#completed)), the rows the `feat/func-enhancement` checklist of 2026-12-06 closed judged again on its code (see [progress](progress.md)), and the rows the later streams of 2026-12-06 built (extensions, DevTools, tab drag, sync and the server features, Tor, collections and more) judged again on their reports, as built, not run; sid-browser at 2.121.0 (`ff2938f8`).

Sid (current code) and sid-browser were compared with Chrome, Edge, Safari, Firefox, Brave and Aside across 203 items. The two Sids were judged by reading source code, and the rest are based on official documentation, press coverage and some background knowledge. None of the browsers were run for testing.

> Commit `92d94bb` (address bar undo and redo) landed while this guide was being written and is not reflected in the judgments or line numbers.

## Contents

| Document | What is in it |
|---|---|
| [Sid gaps and order](sid-gaps.md) | What to build next, unwired screens, every gap by priority |
| [Know-how](know-how.md) | Ideas worth borrowing, and how each browser does them well |
| [Browser profiles](browsers.md) | Facts, strengths, weak points, extra features |
| [Recent changes](recent-changes.md) | Dated releases and retirements |
| [Method and sources](method.md) | How cells were judged, limits, links |
| [Manual checks](manual-checks.md) | One page for the owner's first run: order, expected results, how to start a local sid-server |

## Key findings

1. **Sid's weapon is its AI agent.** Its AI category score is 90, higher than Chrome (60), Edge (57), Brave (55), Firefox (36) and Safari (31). The core is asking directly with Lasso, a Memory Vault that does not give secret values to the model, approval and asking back, and your own API key. Only Aside (95) is further ahead; sid-browser (78) is now behind. Outside AI, built-in ad blocking (partial only in Chrome and Edge, extensions in Safari and Firefox) and the newly added per-profile proxy stand out.
2. **Everyday fundamentals are mostly closed.** The overall score excluding platforms is 86 for Sid and 70–80 for the other five major browsers. Of Sid's cells 38 are Partial, and 21 of those are features built on 2026-12-06 that nobody has run (their notes say "built, not run"). There is 1 item that 4 or more of them support but Sid lacks (an add-on store, which is not required) and 18 that it only half supports; most of those are built, not run, or need credentials, a licence, the owner's custom CEF build or a Windows or Linux machine to run on. Passwords and autofill (83) caught up on 2026-12-04, and page tools (88) did on 2026-12-04 and 2026-12-06 (compiled, not run).
3. **What is left needs outside help.** Signing needs a Developer ID, and update signatures a release key that no one has made yet (the in-app update added on 2026-12-04 trusts only the release's `SHA256SUMS` until then; the signature check, an optional background check and Go back were added on 2026-12-06, compiled, not run), Google's provider an API key (a dangerous site warning from two free lists was added on 2026-12-06, compiled, not run, and Google Web Risk with the person's own key is being added), the custom CEF build that the owner makes at the very end for H.264 and AAC (DRM stays out), the fingerprint patches and the extension badges, and Windows, Linux and Android machines to run the code written for them; external control (the `sid` page commands and `sid mcp`, with an approval per program) was added on 2026-12-05, compiled, not run ([external-control.md](../external-control.md)). [progress.md](progress.md) lists each with what it needs. Everything built on 2026-12-06 is unrun: [manual-checks.md](manual-checks.md) orders the owner's first run. On Windows and Linux popups still lose their opener.
4. **sid-browser was the closest shortcut.** It was the model for much of the 2026-12-04 work, and the gap list notes its implementing files. Shared Rust code can be considered for reuse, but SwiftUI screens must be rewritten in GPUI.
5. **Check the version before referring to sid-browser.** The latest commit e4b2a110 (2.124.0) deletes the Swift app and is moving to a Rust shell, so this comparison is based on the preceding 2.121.0 (ff2938f8). Even in 2.121.0 the service address is empty, so sync, dangerous site list and in-app update do not work, and mock keychain is used for cookie encryption.
6. **The market's topic is how to control AI.** Firefox added a switch to turn AI off, Safari 27 added tab Topics, page watching and an MCP server, and Chrome's auto browse is paid and region-limited. Edge removed Copilot Mode and Collections, and ChatGPT Atlas (August 9) and Arc (December 22) are shutting down.

## Coverage

Platform features are excluded (194 features). Score: Yes = 1, Partial or Extension = 0.5, unweighted.

| Browser | ✅ Yes | 🟡 Partial | 🧩 Extension | 🖼️ UI only | — No | ❔ Unknown | Score |
|---|---|---|---|---|---|---|---|
| Sid | 147 | 38 | 0 | 0 | 3 | 6 | 86 |
| sid-browser | 126 | 24 | 0 | 3 | 36 | 5 | 71 |
| Chrome | 133 | 36 | 7 | 0 | 18 | 0 | 80 |
| Edge | 133 | 38 | 5 | 0 | 13 | 5 | 80 |
| Safari | 117 | 35 | 2 | 0 | 37 | 3 | 70 |
| Firefox | 132 | 26 | 6 | 0 | 25 | 5 | 76 |
| Brave | 145 | 16 | 0 | 0 | 19 | 14 | 79 |
| Aside | 131 | 12 | 0 | 0 | 2 | 49 | 71 |

## Score by category

| Category (features) | Sid | sid-browser | Chrome | Edge | Safari | Firefox | Brave | Aside |
|---|---|---|---|---|---|---|---|---|
| [Platform and basics](features/01-platform-and-basics.md) (9) | 83 | 39 | 94 | 89 | 56 | 100 | 100 | 44 |
| [Tabs and windows](features/02-tabs-and-windows.md) (24) | 100 | 88 | 83 | 90 | 88 | 90 | 92 | 92 |
| [Address bar and search](features/03-address-bar-and-search.md) (16) | 100 | 84 | 88 | 88 | 63 | 97 | 97 | 69 |
| [Page tools](features/04-page-tools.md) (25) | 88 | 70 | 86 | 90 | 90 | 80 | 78 | 64 |
| [Bookmarks, history and downloads](features/05-bookmarks-history-and-downloads.md) (13) | 85 | 65 | 88 | 81 | 85 | 81 | 88 | 77 |
| [Profiles and sync](features/06-profiles-and-sync.md) (10) | 80 | 55 | 85 | 75 | 75 | 90 | 80 | 65 |
| [Passwords and autofill](features/07-passwords-and-autofill.md) (9) | 83 | 72 | 89 | 89 | 100 | 89 | 78 | 89 |
| [Privacy and security](features/08-privacy-and-security.md) (22) | 84 | 55 | 52 | 61 | 64 | 75 | 77 | 34 |
| [Customization and extensions](features/09-customization-and-extensions.md) (13) | 77 | 77 | 92 | 85 | 65 | 88 | 85 | 69 |
| [AI and agents](features/10-ai-and-agents.md) (29) | 90 | 78 | 60 | 57 | 31 | 36 | 55 | 95 |
| [Developer tools](features/11-developer-tools.md) (8) | 75 | 75 | 94 | 88 | 75 | 88 | 75 | 75 |
| [Performance and media](features/12-performance-and-media.md) (6) | 75 | 75 | 83 | 92 | 42 | 50 | 67 | 50 |
| [Accessibility and language](features/13-accessibility-and-language.md) (8) | 75 | 50 | 100 | 88 | 81 | 69 | 63 | 50 |
| [System integration](features/14-system-integration.md) (11) | 59 | 59 | 86 | 91 | 73 | 86 | 95 | 59 |

## What to fix first

1. ~~[Keep translation from bypassing the profile proxy](sid-gaps.md#suggested-order) (Small)~~ done 2026-12-04, compiled, not run
2. ~~[Fix link opening behavior](sid-gaps.md#suggested-order) (Small)~~ done 2026-12-04
3. ~~[Revive login and payment popups](sid-gaps.md#suggested-order) (Medium)~~ done on macOS 2026-12-04, compiled, not run
4. ~~[Save tabs frequently and restore after a crash](sid-gaps.md#suggested-order) (Small–medium)~~ done 2026-12-04
5. ~~[Clean up first-run data and history limit](sid-gaps.md#suggested-order) (Small)~~ done 2026-12-04, compiled, not run
6. ~~[Actually wire up the displayed shortcuts](sid-gaps.md#suggested-order) (Small)~~ done 2026-12-04, compiled, not run
7. ~~[Complete address bar suggestions](sid-gaps.md#suggested-order) (Small–medium)~~ done 2026-12-04
8. ~~[Download controls and warnings](sid-gaps.md#suggested-order) (Medium)~~ done 2026-12-04 except dragging files out; compiled, not run
9. ~~[Complete the password flow](sid-gaps.md#suggested-order) (Medium–large)~~ save and generate done 2026-12-04, compiled, not run
10. [Distribution trust: background updates, signing, dangerous site warnings](sid-gaps.md#suggested-order) (Large; in-app updates done 2026-12-04; a dangerous site warning from free lists, a signature check of updates that needs a release key, an optional background check and Go back done 2026-12-06, compiled, not run; the signing and notarization steps are written and wait for a Developer ID)
11. ~~[AI off switch and permission modes](sid-gaps.md#suggested-order) (Small–medium)~~ done 2026-12-04, compiled, not run
12. [Korean UI](sid-gaps.md#suggested-order) (Medium): menus and bars done 2026-12-04; the Settings pages, history, bookmarks, downloads, agent panel and start page done 2026-12-06, compiled, not run; a few prompts and feed texts left
13. [Parallel agents and external control](sid-gaps.md#suggested-order) (Large; external control done 2026-12-05, parallel runs and scheduled tasks built 2026-12-06, not run)

## Reading the tables

✅ Yes · 🟡 Partial · 🧩 Extension · 🖼️ UI only · — No · ❔ Unknown

For Sid and sid-browser, "Yes" means the code is wired up; neither was built or run for this guide. Rows changed on 2026-12-06 follow a stricter rule: Yes only where the feature could be checked by reading and by unit tests; a feature that is built but needs a run to be known to work is Partial, and its note says "built, not run" (a row that was already Yes keeps it). Source line numbers refer to the commits above and drift as the code changes.

## Keeping it current

When a feature changes in Sid, update its row and bullet in the matching file under `features/`, its category score, the coverage table above and [sid-gaps.md](sid-gaps.md). `python3 score.py` recounts every category and the coverage table and names any written score that disagrees; `python3 score.py --gaps` lists the basics Sid lacks or half supports. Work in progress on the gaps is tracked in [progress.md](progress.md).
