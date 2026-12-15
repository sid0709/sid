# Sid's engine patches (stream P, 2026-12-06)

The custom CEF 158 build that the owner starts at the very end (`packaging/cef-build/build.py`, H.264 and AAC, official PGO and ThinLTO) also carries Sid's own changes to Chromium and CEF. They close two kinds of gap that stock CEF cannot: fingerprint protection (`f:priv-fingerprint`) and the parts of Chrome's extension system that a toolbar-less page window hides (badge, title and icon of an extension's button, `activeTab` and `chrome.action.onClicked`, the "current window" of a popup).

**Status: written and checked against the public source, never compiled and never run.** There is no Chromium checkout on this Mac. What was checked: every patch applies to the files of Chromium 158.0.8127.108 and CEF 158.0.7 (commit `8900448`) on macOS, Windows and Linux, each header Sid's own C++ includes exists at that tag, and each Chromium or CEF function that C++ or a hook calls is still declared there (`check_patches.py`, below). What was not: that the C++ compiles and works. `build.py --compile-first` compiles Sid's own files first, a few minutes into the build, which is where that is found out.

## What is in `packaging/cef-build/engine/`

```
engine/
  REVISION                   a number (1), raised with every change Sid could notice; include/sid_engine.h says the same (a test checks)
  patches/<part>/chromium/   changes to Chromium's own files   (-p0, `git diff --no-prefix`, as CEF's patcher reads them)
  patches/<part>/cef/        changes to CEF's own files
  src/<part>/<tree path>     new files, copied into chromium/src as they are
  include/sid_engine.h       the C API Sid calls (one copy: the build copies it to cef/libcef/browser/sid/)
  anchors.txt                functions of Chromium and CEF that Sid's C++ and hooks call, one `file :: regex` per line
  engine_source.py           reads public source (googlesource at a tag, GitHub at a commit), cached on disk
  check_patches.py           does all of this fit a version?
  port_patch.py              moves the patches to the next version
  hooks.py                   the build's verify stage: the built library must carry Sid's marker
```

`<part>` is `common` (every system) or `macos`, `windows`, `linux`. A name is in one place only. The build (`build.py`, stream C; its contract is "Sid's own changes to the engine" in [`cef-codecs.md`](cef-codecs.md)) uses the folder in two stages: `check` runs `check_patches.py --cef-version <full> --system <os>` before anything big is downloaded (`--skip-check` leaves it out), and `engine` copies `src/` and `include/` into the checkout and puts the patches into CEF's own patch list after CEF's patches, where CEF's patcher applies them when `configure` runs it. `--compile-first` compiles Sid's own C++ first. After `verify`, `hooks.py` looks for `sid_engine_info`, the identity switch and the extension marker inside the built library and fails the build if they are missing (a build without the engine stage is a stock CEF with codecs).

## The set: what was kept, adapted, dropped, and why

The reference browser (`/Users/robin/Desktop/Utils/sid-browser/engine`, pinned to CEF 156.0.30) has 33 patches. They are of two families. The **fingerprint and identity family** reads one setting in Blink and does not care how the app hosts pages. The **hosting family** exists because the reference lets Chromium's `Browser` own a window's tabs through its `sid_hosting` C API, and its window (`SidWindow`) is not a `BrowserView`. Sid does not do that: every page is a Chrome-style CEF Views window (`docs/chrome-runtime.md`), which is a real `BrowserView`. At 158.0.8127.108 `BrowserView::InitViews` ends with `CHECK(toolbar_button_provider)` (`chrome/browser/ui/views/frame/browser_view.cc`), so a `BrowserView` always has one, and the places the reference patched for a missing `BrowserView` or toolbar do not crash for Sid.

| Reference patch | System | Decision | Why |
|---|---|---|---|
| `build` | all | keep | Sid's Blink files join the platform component. |
| `timezone`, `cores`, `screen`, `canvas`, `webgl`, `audio`, `voices` | all | keep | The hooks of the fingerprint setting, a line or two each; applied unchanged to 158 (only line numbers moved). |
| `user_agent` | all | keep, **flagged** | Every profile's client-hint brands become "Google Chrome" (`navigator.userAgentData`, `Sec-CH-UA`). It is global, not per profile, and not tied to the setting. See "Decisions". |
| `fonts` | macOS, Windows, Linux | keep | The per-system font filter (macOS's own fonts, Windows 11's list, an Ubuntu desktop's), now only when the setting says `fonts` (Strong). |
| `cef/browser_client` | all | keep | CEF's browser process reads the profile's `sid.identity` and `sid.lang` preferences and puts `--sid-identity` and `--lang` on every renderer of that profile. |
| `dump_severity` | all | keep | `GetDumpSeverity` dumps and goes on instead of aborting. A no-op in an official build; the `fast` profile (not official) needs it: Chromium aborts at launch on a `DUMP_WILL_BE_*` otherwise (the reference's note of 2026-11-04). |
| `session_restore` | all | keep, one hunk added | `SessionService::ShouldRestore` is false on CEF: Sid's pages are `TYPE_POPUP` browsers and `IsRelevantWindowType` saves popups at 158 (`session_service.cc`), so the last session's windows came back as stray Chromium windows at launch. The patch includes CEF's build flags, and at 158 `session_service.cc` is in the GN target `//chrome/browser/sessions:impl`, not in `//chrome/browser:browser` where CEF's own patch adds that dependency: one hunk adds it, or a clean build could compile the file before the header exists. The stray-window handler of stream X stays as the second line. |
| `cef/extension_host_info` | all | keep | An extension's background page, offscreen document or side panel has no `CefBrowser`, so its renderer waited out CEF's two-second timeout before it could load. Answered at once. Applies to stock-style Chrome extensions on any CEF Chrome-style page, not only to the reference's hosting. |
| `cef/permission_os_step` | all | keep | Crash fix: a page's permission element (`<usermedia>`, Google Meet) asks in two steps, and CEF's prompt handed the second step (the operating system's own) to the client like the first, which ran a callback twice (`CHECK(!holder_.is_null())`). Sid answers `OnShowPermissionPrompt` itself and does not turn the elements off, so it can hit the same crash. |
| `cef/framework_thinlto` (macOS) | macOS | keep | Chrome's Mac framework opts into link-step ThinLTO (`thinlto_optimize_max`); CEF's keeps the default, so an official build would not optimize in the link. This is what makes the owner's "fastest at run time" real. |
| `thinlto_cache` | all (acts on Apple) | keep | The ThinLTO cache cap: on a Mac with a tight disk the official link needed twice the room (the reference ran out of disk with 58 GB free). This Mac has about 190 GB. Compatible with stream C's own edit of `-Wl,--thinlto-jobs` (a different line, restored before CEF's patcher runs). |
| `rlz_store` | macOS, Windows | adapt | RLZ's store goes in `SID/RLZ` and `Software\SID`, not Google Chrome's `Google/RLZ` and `Software\Google`. CEF keeps RLZ built (Widevine's storage id) and writes there. The reference's names are replaced by Sid's. |
| `native_messaging_hosts` | Linux | keep | Chrome's Linux host folders are read after Sid's own: a password manager's desktop app installs its host for Chrome. Sid has no mirror on Linux. |
| `native_messaging_hosts` | macOS | **drop** | Sid already copies the host manifests of Chrome, Chromium, Edge, Brave and Vivaldi (`extensions/native_messaging.rs`). Windows keeps its registry lookup unpatched (the reference has no Windows patch either). |
| `sid_hosting` (+ `sid_hosting_mac`) | all | **drop** | The hosting itself: a `Browser` per app window with a `TabStripModel`, Sid's `SidWindow`, a C API of 500 lines. Sid keeps tabs in `browser-core` and pages in their own windows, by `AGENTS.md`. |
| `window_features`, `tab_dialog_host`, `modal_dialog_host`, `extension_install_ui`, `extension_dialogs` | all / macOS | **drop** | Each exists for a `Browser` without a `BrowserView` (see above). `extension_install_ui` also no longer ports cleanly (a conflict at 158), and `extension_dialogs` calls the hosting's `sid::NotifyExtensionInstalled`. |
| `extension_side_panel` | all | **drop** | Hands an extension's side panel page to the hosting's `SidSidePanelUI`. See "Not built". |
| `devtools_docking` | all | **drop** | Sid docks DevTools itself, on the right, as its own view beside the page. Left or bottom would be a change to that layout in Sid, not to the engine. The reference patch docks DevTools inside a hosted window's tab, which needs the hosting. |
| `xcode_identity` | macOS | **drop** | Keeps a build directory's Xcode identity so that an Xcode update does not recompile everything. Stream C's `build.py` stops on a changed Xcode (`--adopt-xcode` accepts it) and the owner builds once. Worth porting if builds become routine. |
| new: `cef/sid_engine` | all | **new** | Adds Sid's three C++ files to `libcef_static` in CEF's `BUILD.gn`, and `sid_engine_*` to the Linux export list (`libcef_dll/libcef.lst` exports only `cef_*`: without this `dlsym` finds nothing on Linux). |
| new: `chromium/extension_current_window` | all | **new** | Two hooks of four lines each, in `GetCurrentWindowController` and `windows_util::GetControllerFromWindowID`. See "Extension fidelity". |

Result: 20 patches for macOS, 19 for Windows and for Linux (the macOS-only ones are `framework_thinlto`, `rlz_store` and `fonts`; Windows has `rlz_store` and `fonts`; Linux `fonts` and `native_messaging_hosts`), plus 8 new files.

## Fingerprint protection (`f:priv-fingerprint`)

**On Sid's side** (Rust, [`progress/P-rust.md`](browser-comparison/progress/P-rust.md)): Settings > Privacy has "Fingerprint protection": Off, Standard, Strong, saved per profile. The first time it leaves Off the profile gets 64 random bits (16 hex digits) as its seed, never shared between profiles (not exported, not synced, not copied by an import) and not used by private windows, which get one made per run. Sid registers the preferences `sid.identity` and `sid.lang` of the request context (`on_register_custom_preferences`, stock CEF) and writes `sid.identity` when the level, seed or time zone changes. On stock CEF the row shows "Needs Sid's own engine build" and has no control.

**How Sid knows the engine is Sid's:** the patched libcef exports one C function, `const char *sid_engine_info(void)`, that returns a static JSON text, `{"revision":2,"cef":"158.0.7+g8900448+chromium-158.0.8127.108","features":["fingerprint","extension-actions","extension-install"]}` (`sid_engine_info.cc`, `include/sid_engine.h`). Sid looks it up at run time (`crates/engine-cef/src/sid_engine.rs`: `dlopen(RTLD_NOLOAD)` and `dlsym` on the framework on macOS, `dlsym` on Linux, `GetProcAddress` on Windows) and does nothing that needs the engine unless `features` lists it. On Linux libcef exports only `cef_*` (`libcef_dll/libcef.lst`), so `cef/sid_engine.patch` adds `sid_engine_*` there; macOS and Windows export it by `visibility("default")` and `dllexport`. The build's `verify` stage looks for the same function in the built library (`hooks.py`).

**The contract** (`sid.identity` is base64 of this JSON; the C++ ignores unknown fields and reads a missing one as zero; a test compares both sides' field names):
`{"v":1,"seed":"<16 hex>","level":1|2,"timezone":"<IANA or empty>","cores":<int, 0 = real>,"canvas":bool,"audio":bool,"fonts":bool,"voices":bool,"screen_bucket":bool}`.

| | Standard | Strong |
|---|---|---|
| Canvas (`toDataURL`, `toBlob`, `convertToBlob`, `getImageData`) and WebGL `readPixels` | seeded noise: one step in one colour on one in eight of the anti-aliased edge pixels, only at read-back; what is on screen is untouched | same |
| Audio (`OfflineAudioContext` output, `getFloatFrequencyData`) | seeded noise of a ten-millionth on one in sixteen samples; silence stays silent | same |
| `navigator.hardwareConcurrency` (pages and workers) | the real count, at most 8 | 4 (the real count on a machine with fewer) |
| Fonts a page finds by name (CSS, canvas, `local()`) | all, as before | only the system's own (macOS `/System/Library`, Windows 11's list, Ubuntu's families) |
| `speechSynthesis.getVoices()` | as before | Google Chrome's 19 voices are listed after the system's |
| `screen.*` and CSS `device-width`/`height` | as before | the largest of 1280x720, 1366x768, 1440x900, 1536x864, 1600x900, 1680x1050, 1920x1080, 2560x1440, 3840x2160 that fits the real screen (never larger), keeping the real menu bar and Dock insets |
| Time zone (`Date`, `Intl`, workers) | the profile's "Time zone pages see" when set, from the renderer's first instruction (ICU's default), where the DevTools override reached pages only | same |

Honest limits (the Settings text says them too): it makes some measurements noisy or uniform. It is not Tor Browser. It does not hide the IP address, WebRTC, the TLS handshake, the server-side view, or what a person's behaviour gives away, and a site that compares results across visits sees the same noise each time (stable per profile, on purpose, so that sites do not break). A change reaches pages opened afterwards; a renderer that is already running keeps what it had, so "restart Sid to be sure".

Not carried over from the reference: its persona (a profile passing for another Mac: chip names, screen catalogue, `--lang`). The C++ still reads `screen_width`, `screen_height`, `gpu_from`, `gpu_to` and `sid.lang`; Sid never sets them in this revision.

## Extension fidelity

Chrome's extension system runs in Sid's Chrome-style pages (stream X). What stream X listed as unreachable ("`docs/chrome-runtime.md`, Risks 2 to 4"), and what this stream found by reading 158.0.8127.108:

| Wanted | What stock CEF gives | What was done |
|---|---|---|
| Badge text and colours, title, per-tab icon of an extension's button | Chrome keeps them in `ExtensionAction` (`extensions/browser/extension_action.h`), but only its own toolbar reads them | `sid_engine_extension_actions(browser_id)` returns a JSON snapshot for the page (id, name, type, title, badge, `badge_bg`, `badge_fg`, `visible`, `popup`, `icon_png`); `sid_engine_extension_action_serial()` goes up whenever any extension changes its action (an `ExtensionActionDispatcher::Observer`), so Sid asks for the snapshot only when it changed. |
| A click that works as in Chrome: `activeTab` granted, `chrome.action.onClicked` fired for an extension with no popup, blocked scripts run | Sid opens the popup page itself, so none of this ran, and an extension with no popup did nothing | `sid_engine_extension_action_run(browser_id, extension_id)` calls Chromium's own `ExtensionActionRunner::RunAction(extension, true)` and answers `DONE`, `SHOW_POPUP` (Sid opens `popup` itself) or `TOGGLE_SIDE_PANEL`. |
| `chrome.tabs.query({active: true, currentWindow: true})`, `chrome.windows.getCurrent` from a popup | Sid's popup is a window of its own, so "current window" is the popup, which finds itself | `sid_engine_extension_popup_attach(popup_browser_id, owner_browser_id)` tells the engine whose popup it is; `extension_current_window.patch` makes the two places that answer "the current window" answer with the owner's window (`BrowserExtensionWindowController` of the owner's `BrowserWindowInterface`, found through `tabs::TabInterface`): `ChromeExtensionFunctionDetails::GetCurrentWindowController`, which `tabs.query` (`TabsQueryFunction::Run` in `tabs_api.cc`) and the other `tabs.*` calls use, and `windows_util::GetControllerFromWindowID` for the current window id, which `windows.getCurrent` and `windows.get(-2)` use. Four lines each. The attachment ends when the popup's page goes away. |
| Extension items in the **page's** context menu (`chrome.contextMenus`) | Already given: CEF's Chrome-style menu observer runs `InitMenu` **last** (CEF's `chrome_browser_context_menus` patch: "so that the observer can optionally modify previously created items"), so the `MenuModel` that `OnBeforeContextMenu` gets already holds the extensions' entries (command ids in Chrome's extension range) | **No engine patch.** Sid's `client/context_menu.rs` used to call `model.clear()` and draw its own menu, which dropped them. Done by stream Z (built, not run): `client/context_menu/items.rs` keeps the entries whose command numbers are in Chromium's extension range (49000 to 50000 at 158) and takes everything else out of the model, `PageMenu.extensions` carries them to Sid's own menu (`chrome/popup/native/extension_items.rs`), `ContextMenuHandler::run_context_menu` holds CEF's `RunContextMenuCallback` (`Events::hold_menu`), `Engine::run_page_menu_command` calls `cont(command, 0)` so Chromium runs the click, and `Engine::cancel_page_menu` calls `cancel()` when the menu closes another way. It works on stock CEF in Chrome style as well, since no patch is needed; with no extension entry the model is emptied as before. |
| The button's own context menu (Manage, Remove, Options, "can read and change site data") | Chrome's `ExtensionContextMenuModel` | **Not built.** Sid can offer Options (the manifest's `options_page`), Manage (`chrome://extensions/?id=`) and Pin from what it already has; Remove stays on Chromium's manager page. |
| Side panels (`chrome.sidePanel`) | No place to show them | **Not built.** The reference's patch hands the panel's page to its hosting's `SidSidePanelUI`; a Sid design would show the panel's page (`chrome-extension://<id>/<path>`) in a docked pane like DevTools, and would need the same owner attachment as a popup (`sid_engine_extension_popup_attach` serves it) and `SidePanelService::GetOptions` for the path. `sid_engine_extension_action_run` already answers `TOGGLE_SIDE_PANEL`. |
| Installing an extension that sync or Chrome on this computer brought, without a prompt | Only Chrome Sync installs that way (`ExtensionSyncService::ApplySyncData`), and Sid's sync is its own; CEF has no install call | `sid_engine_extension_install(browser_id, extension_id, version)` (`sid_extension_install.cc`, revision 2) does what Chrome Sync does: `PendingExtensionManager::AddFromSync` with the Store's update address, then `ExtensionService::CheckForUpdatesSoon`. The updater fetches the CRX and installs it silently; it grants the permissions only when the Store gives the `version` asked for (`ExtensionUpdater`, `set_expected_version`), otherwise the extension is installed and kept off until the person allows them in `chrome://extensions`, as in Chrome. The Rust side is `sid_engine/install.rs` and `runtime/extension_install.rs`; the desktop asks once per extension and device (`AccountPreferences.offered_extensions`). Built and checked with `check_patches.py`, not compiled or run. |
| The "extension added" bubble after an install | Chrome anchors it to a toolbar button that Sid's windows do not show | **Not built**, and not a crash: at 158 `ShowExtensionPostInstallDialog` falls back to a modal dialog when there is no extensions container. Settings > Extensions shows the new extension within seconds. |
| `chrome.tabs` showing Sid's tabs as one window's tabs, `windowType: "normal"` | Every Sid page is a `TYPE_POPUP` browser in a window of its own: `tabs.query({})` lists all of them (each as the only tab of its window, window type "popup"), and `{active: true}` without `currentWindow` finds one per window | **Not built.** This is what the reference's hosting fixes (a `Browser` with a real `TabStripModel`), at the price of the hosting patches and a second owner of tab order; `AGENTS.md` forbids that. Two smaller hooks are possible if an extension needs them: report the window type "normal" for Sid's page windows (`GetTabsWindowType`), and skip popups in `GetLastActiveBrowserWithProfile` for `lastFocusedWindow`. |

How a click goes (the Rust side is `crates/engine-cef/src/sid_engine/actions.rs`, `Engine::run_extension_action` and `window/extensions/button.rs`, written by stream Z, built and not run; the engine API is in `include/sid_engine.h`): on press, call `run(browser_id, id)`; `SHOW_POPUP`: open the `popup` URL from the snapshot in Sid's own popup window (`extensions/popup.rs`), then call `popup_attach(popup_browser_id, owner_browser_id)` once its `CefBrowser` exists and `popup_detach` when it closes. Draw the badge and title from the snapshot and refresh it when `serial()` changes. Everything is called on CEF's UI thread; on stock CEF none of these functions exist and `engine_cef::sid_engine::engine_info()` is `None`.

## Porting to the next version (160)

```sh
cd /Users/robin/Desktop/Utils/sid
python3 packaging/cef-build/engine/check_patches.py --cef-version 160.0.x          # which patches no longer apply
python3 packaging/cef-build/engine/port_patch.py --from 158.0.7 --to 160.0.x \
    --patches packaging/cef-build/engine/patches --out /tmp/ported-160 --json /tmp/ported-160.json
```

A short version is looked up in an installed SDK's `archive.json` (`CEF_PATH` or `~/sid-shell-cef`) and then in CEF's build index; give the full version (`160.0.x+g<commit>+chromium-160.0.y.z`) when neither has it. `port_patch.py` fetches, for each file a patch touches, Chromium's file at the old and the new tag with CEF's own patches applied (the state Sid's patches meet), and for each file: applies the old patch to the old file; tries it on the new file as it is (`unchanged`, or `refreshed` with new line numbers and context); otherwise runs `git merge-file` (base = old file, ours = old file with Sid's change, theirs = new file) and writes the difference from the new file (`merged`). A conflict is never written as a patch: the merged file with markers goes to `<out>/CONFLICTS/` and the exit code is 1. Every patch written is applied again to the new file and must give exactly the merged text, and a line the old patch added that has changed is reported. Then copy the result over `patches/`, run `check_patches.py` until it passes, read the anchors it reports missing (a moved header or function), fix Sid's C++ and `anchors.txt`, raise `REVISION` and `SID_ENGINE_REVISION` together, and run `build.py --compile-first`.

The 158 port itself (156.0.8078.96 to 158.0.8127.108) ran unattended: 25 of 33 patches were `refreshed`, 4 `unchanged`, 3 `merged`, and only `extension_install_ui` conflicted, a patch that was dropped anyway. `check_patches.py` takes a few seconds with a warm cache and about a minute cold (it fetches about 260 single text files from googlesource and GitHub, mostly CEF's own patches; nothing else is downloaded).

## What `check_patches.py` checks, and what it cannot

For each system: the patches Sid's build would apply (every system's and its own, Chromium's first, each by name) go on top of CEF's own patches, on the files they share, as `git apply` would. Then the anchors (`anchors.txt`, 76 now), the headers that Sid's own C++ and the patches include (51 now; generated headers and files of other repositories such as Skia are skipped), whether each `sid::Name` a patch calls is declared in a header of Sid's, and whether `REVISION` and `sid_engine.h` agree. `--verbose` lists hints: a name a hook line uses that appears nowhere else in its file, which may be a renamed variable (most are functions of headers). It cannot say that the C++ compiles or does the right thing.

Tests: `python3 -m unittest packaging/tests/test_engine_patches.py` (38 offline tests with a made-up Chromium and CEF: the readers, the port statuses unchanged / refreshed / merged / conflict / already upstream / stale, a whole run, the checker, the verify hook, and the folder's own consistency, including that Sid's Rust side and the C++ read the same fields and symbol names). The whole packaging suite is 195 tests.

## Decisions taken without the owner

1. **`user_agent` kept as the reference has it**: the brands list says "Google Chrome" for every profile, with the setting off too. It helps with sites that gate features on that brand and makes Sid look like the largest crowd; it also says something untrue about what the browser is. To drop it, delete `patches/common/chromium/user_agent.patch` and raise `REVISION`. The user agent string itself is not touched by it (Sid's identity presets still work).
2. **Levels**: Standard changes only measurements (noise, cores at most 8); Strong also makes fonts, voices, screen and cores uniform. Levels are Sid's; the reference had a persona instead.
3. **A private window never uses the profile's seed.** One random seed per run, shared by the private windows of that run.
4. **No `BUILDFLAG(ENABLE_CEF)` guard** in the hook lines of Chromium files: these patches only exist in CEF's tree, and the guard would have needed a GN dependency edit in a large target for no gain.
5. **Names**: C functions are `sid_engine_*` (the Linux export list is a pattern), preferences `sid.identity` and `sid.lang`, the switch `--sid-identity`.
6. **`rlz_store` keeps RLZ built** and moves its store to `SID`.

## Manual checks for the final run

Build with `python3 packaging/cef-build/build.py` (the `check` stage answers first). Then:

1. `python3 -m unittest packaging/tests/test_engine_patches.py` still passes, and after `build.py` finishes, its `verify` line says "Sid's engine revision 2: ... carries sid_engine_info, the identity switch and the extension actions". `nm -gU "Chromium Embedded Framework" | grep sid_engine` lists eight functions.
2. Start Sid on the new framework: Settings > Privacy shows a popup (Off / Standard / Strong), not "Needs Sid's own engine build". In a private window the row is absent.
3. Standard: <https://browserleaks.com/canvas>, <https://abrahamjuliot.github.io/creepjs/>: the canvas and audio hashes differ from Off and are the same after restarting Sid; another profile with Standard has other hashes; a private window has hashes of its own, different after a restart. `navigator.hardwareConcurrency` is at most 8.
4. Strong: `navigator.hardwareConcurrency` is 4; the font list is short; `screen.width` x `height` is one of the common sizes; `speechSynthesis.getVoices()` has "Google US English"; a page that draws with an installed font gets the fallback.
5. Fingerprint results before and after with AmIUnique (<https://amiunique.org/fingerprint>): the canvas and the fonts attributes change; do not expect the overall uniqueness to vanish.
6. Time zone: set "Time zone pages see" to `America/New_York` with Standard on: `new Date().getTimezoneOffset()` in a page and in a dedicated worker agree (before the patch only the page did).
7. Extensions (Chrome Web Store, in a normal tab): install one whose button shows a badge (uBlock Origin Lite shows a count, Gmail Checker or a "tab counter" extension): pin it, load pages: the snapshot's `badge` and `title` change (read through the engine call until Sid's toolbar draws them).
8. An extension with no popup that listens to `chrome.action.onClicked`: pressing its button fires the event (`run` answers `DONE`).
9. An extension whose popup calls `chrome.tabs.query({active: true, currentWindow: true})`: with the popup attached it gets the page, not the popup; without `popup_attach` it gets the popup (the old behaviour).
10. A Google Meet call with camera and microphone: no crash at the permission element's second step.
11. After a Sid start with an extension installed, open `chrome://extensions` once and reopen: no stray window of an old session appears (`session_restore`).
12. Extensions brought by sync: in a new profile, sign in, "Yes, I'm in" with Chrome on the Mac holding a Store extension (or another Sid device that has one): after the first sync it installs without a prompt and is on; `chrome://extensions` lists it as from the Chrome Web Store. Remove it: it does not come back after the next sync.
13. On the `fast` profile (not official): Sid starts (`dump_severity`). On Linux, `nm -D libcef.so | grep sid_engine` finds the functions.

## Candidate patches found in the first runs (2026-12-07), not applied

Both are one-line CEF changes that need the whole build of `packaging/cef-build/` run again; Sid works around each in its own code until then (`progress/fixes-2026-12-07.md`).

- **A missing popup record** (`cef/libcef/browser/browser_info_manager.cc`, `CefBrowserInfoManager::WebContentsCreated`): `PopPendingPopup` can return null (a popup filed under the other runtime style) and the code dereferences it, the `DCHECK` being compiled out. The guard: return a flag, and in `ChromeBrowserDelegate::OnPopupWebContentsCreated` leave the contents to Chrome's default handling when there is no record, as `AddWebContents` already does ("Pending popup information may be missing in cases where chrome::AddWebContents is called directly from the Chrome UI"). Sid no longer gives a Chrome opener the window that caused it.
- **Find does not scroll** (`cef/libcef/browser/browser_host_base.cc`, `CefBrowserHostBase::Find`): Chromium 158's `FindTabHelper::StartFinding` has `scroll_to_match` before `run_synchronously_for_testing`, so CEF's `false` for the latter turns scrolling off. Pass `/*scroll_to_match=*/true` and, if wanted, `find_match = true` always. Sid asks every search for its match and scrolls the match into view with a script (`client/find.rs`).

## Open questions

- `user_agent` (decision 1 above): the owner may prefer Chromium's honest brand.
- The Windows native messaging lookup (registry) has no patch anywhere; Sid copies nothing there. A password manager's desktop integration on Windows may not find its host.
- Whether Sid should host popups through Chromium's own `ExtensionPopup` (anchored to a screen rectangle) instead of its own popup window: it would give the exact Chrome behaviour (`ExtensionViewHost` bound to the page's `Browser`) with no owner hook, but its bubble needs `views::BubbleAnchor` plumbing that could not be read to the end without a compile.
