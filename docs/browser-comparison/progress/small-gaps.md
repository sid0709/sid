# Small browser gaps

| ID | Name | Status | Changes | Remaining |
| --- | --- | --- | --- | --- |
| WP8 | Drag a download out | done | Completed downloads use AppKit file drag on macOS or OLE `CF_HDROP` on Windows. The engine validates the recorded ID and path. Path and settings-operation tests and the Windows leaf cross-check passed. | Validate Finder, Explorer, desktop and mail drops. The Linux build omits the gesture. |
| WP9 | Dictation | partial (not run) | Localized composer mic, macOS Speech and AVAudioEngine, permission metadata and Windows WinRT adapter. Focused draft, language and stop-state tests passed. | Verify the native permission and writing flows. The Windows MSI does not have the identity required for WinRT dictation. |
| WP10 | WebDriver bundle | partial (not run) | ChromeDriver `158.0.8127.107` matches CEF's Chromium build `158.0.8127.108`. Verification script, Windows SHA-256 pins, ephemeral loopback option and bilingual banner. Three Python tests and the Rust port parser test passed. | Direct download blocked by DNS in this session. macOS and Linux SHA-256 pins and live WebDriver attachment are pending. |
| WP11 | Parallel agent runs | partial (not run) | Runs panel, three shared slots, CEF parked pages and persisted completion status. Approval is bound to the observed document, its URL fragment and the specific request. Scoped approval and run-state tests passed with the crates.io `sid-harness` release. | Check tab-scoped actions, concurrent approvals, live pause/cancel and scheduled jobs. |
| WP12 | UA presets and renderer eviction | done | Chrome 158 presets and older preset migration, typed memory eviction and reload handling. Browser-core suite passed. | Confirm the actual UA and recovery after renderer eviction. |
| WP13 | Google Web Risk | done | Opt-in prefix-list provider with per-profile credentials and confirmed-hash caching. Ten focused tests cover redirects, stale navigations, disabled providers, profile isolation and the lookup protocol. [Source and implementation notes](../../web-risk.md) | Verify credentials and hash-only lookups with a Google Cloud test project. |
| WP14 | Clear the HTTP cache for every range | done | Native CEF clearing covers profile and container HTTP caches for any selected range. Cookies retain their separate time cutoff. Settings tests passed. | Check time ranges in a normal profile and a container. The Advanced link was omitted because the Chromium dialog could not be verified. |
| WP15 | Page text in history questions | done | Profile-local Readability extraction, SQLite FTS5, settings and bounded excerpts in Ask History. Capture starts after a ten-second dwell. Tests cover consent, ranking, retention and excluded sites. | Verify render-process extraction and deletion in the app. |
| WP16 | Korean UI pass | done | Typed threat-feed errors, profile-transfer counts, dialogs, menu strings and a literal-candidate scanner. All 26 locale tests and the every-Settings-page Korean render passed. | Review native prompts and wrapping in the app. |

## Manual checks

1. **WP8.** Drag a completed download to Finder or File Explorer, the desktop and an app that accepts file drops. Verify incomplete and missing files cannot start a drag.
2. **WP9.** On a packaged build, grant and deny the permissions, dictate Korean and English, stop, start again and send the composed text deliberately.
3. **WP10.** Start a separate test session with `SID_REMOTE_DEBUGGING_PORT=0`, confirm the loopback listener and banner, attach a supported client following [the developer guide](../../webdriver.md), then repeat with the environment variable unset.
4. **WP11.** Start three runs in separate tabs, switch between them and try to start a fourth. Check each task's tab, approval, pause and cancellation. Reload the same URL while a run waits for approval and confirm the earlier approval does not act on the new page.
5. **WP12.** Load a profile with the Chrome 156 preset and a separate custom UA. Check that the old preset updates and the custom string still applies. Activate an evicted tab and compare it to a genuine renderer crash.
6. **WP13.** Enable Google Web Risk with a test key. Try a harmless official test URL and a feed-only match. Check attribution, retries and prefix-only lookups. Disable Web Risk during a pending lookup and check that its late result cannot open a warning page.
7. **WP14.** Select cache and cookies with a recent cutoff. The HTTP cache is cleared for the profile and its containers, while cookies older than the cutoff remain.
8. **WP15.** Enable the index, leave an article open for ten seconds and ask about a phrase from its body. Inspect the size readout. Repeat with a private tab, guest window and excluded site. Pause and re-enable indexing, then test Clear index and Clear browsing history.
9. **WP16.** In Korean mode, check menus, native prompts, archive replacement counts and threat-feed status. Switch to English and repeat a Settings form to check both languages.

## Verification

- The combined desktop and CEF suites passed with the socket-dependent tests filtered. Those tests can bind their local servers in a host test run. The first managed run returned `Operation not permitted` for TCP or Unix socket binds.
- The account, browser-core, mobile bridge and proxy-relay suites passed. One mobile test that downloads a real public list was ignored as configured.
- The tests used CEF 158.0.7. No browser, simulator or native drag was launched.
