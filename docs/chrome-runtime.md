# Chrome runtime style for Sid's tabs (decision record, 2026-12-06)

Stream X. Written from CEF's headers (156.0.31 on disk, 158 on branch `8127`), CEF's sources on GitHub, and the reference browser's own record of the same work on CEF 154 (`sid-browser/docs/extensions-plan.md`, `engine-hosting-plan.md`, `macos-dependency/engine-host.md`). The code is compiled and unit tested; **nothing was run**. What the final run must settle is in the progress file ([`browser-comparison/progress/chrome-runtime.md`](browser-comparison/progress/chrome-runtime.md)).

## Answer in short

Chrome's extension system exists only in **Chrome style** browsers (CEF's words for M125 and later: "The Alloy extension API is not supported ... The Chrome extension API is supported with Chrome style browsers/windows only"). Sid's tabs were Alloy, so extensions could not run in them, and the Chrome Web Store's button, which installs only through Chrome style, said "Add to Chrome" and did nothing. A Chrome style page cannot be hosted the way Sid hosts its pages on every system:

| System | Alloy before | Chrome style | What Sid does |
|---|---|---|---|
| macOS | `set_as_child` into an AppKit view | **Not with a parent view**: `cef_types_mac.h` (156 and 158): "Alloy style will always be used if |windowless_rendering_enabled| is true or if |parent_view| is provided"; `browser_host_create.cc` (`MaybeSetWindowInfo`): "Chrome style is not supported with native parent on MacOS. See issue #3294"; `chrome_child_window.cc` (`8127`) returns a null parent on macOS. Chrome style on a Mac is a window of the Views framework only | A frameless Views window per page, a child `NSWindow` of Sid's window kept over the page's rectangle: what the reference app's stage B did on stock CEF 154 |
| Windows | `set_as_child` of an HWND | **Yes**: `chrome_child_window.cc` (`MaybeCreateChildBrowser`) makes a Views `CefWindowImpl` as a child of `parent_window` when a Chrome style browser has one | The same `set_as_child`, with `runtime_style = CHROME` |
| Linux | windowless, frames painted in GPUI | **No**: Chrome style is never windowless (`MaybeSetWindowInfo`); an X11 child would be possible in principle (the code above) but Sid has no native child hosting on Linux, and Wayland has no parent window | Alloy stays; the extension features say "not available on Linux yet" |

Chrome style is **on by default** on macOS and Windows. The escape hatch is `RuntimePreferences.runtime_style` (Settings > Extensions, "Use Chrome runtime (needed for extensions)", read at launch) and the environment variable `SID_RUNTIME_STYLE=alloy|chrome`, which wins over the setting. A page keeps the style it was made in; a Mac window that cannot lose its frame makes that page and the next ones Alloy by itself.

No contract of other streams changes: `Engine`'s public methods (`show`, `resize`, `set_overlay`, `hide_active`, popups, events) keep their signatures. D (DevTools) docks its pane as an Alloy child view beside the page, which a Chrome page's window over the page area does not cover.

## Evidence

- **Views-hosted Chrome browsers are `Browser::TYPE_POPUP`** (`chrome_browser_host_impl.cc`: "if (chrome_params.type == TYPE_NORMAL) { // Don't show most controls. ... type = TYPE_POPUP; ... is_trusted_source = true }"; issue #4287 reads the same). No Chrome tab strip or toolbar in the page's window; an extension that asks for `windowType: "normal"` finds no window.
- **One Chrome style BrowserView per Window** (`cef_types_runtime.h`; `browser_view_impl.cc` `AddedToWidget`: "Cannot add multiple Chrome style BrowserViews"): one window per page.
- **A view's browser is made when the view joins a Window** (`CefBrowserViewImpl::Create` only stores parameters). Sid therefore takes the frame off the empty window first, adds the view after, and completes the page when `OnBrowserCreated` has told its browser.
- **A frameless Views window keeps its frame on a Mac**: the reference app's log on CEF 154 showed style mask `0xf` although `IsFrameless` was true; setting the style mask to borderless before the first show worked ("the frame is off: style mask 0, can become key 1").
- **Chromium's own UI may make browsers Sid did not ask for** (an extension's `chrome.tabs.create` on install). CEF asks `CefBrowserProcessHandler::GetDefaultClient`; with none the browser is unmanaged and blocks shutdown. Sid gives such a browser a client that only tracks it and closes it at quit; the window is shown as Chromium made it.
- **No client API for extensions** in 156 or 158: neither has a `cef_extension*.h` (the Alloy `CefExtension` API went in M128). Toolbar actions, badges, popups, install prompts and the extension list are Chrome's own UI, which a page with `CEF_CTT_NONE` does not show. A client can read the profile's preferences (`extensions.settings`, `extensions.pinned_extensions`), write the pinned list, and open Chrome's own pages (`chrome://extensions`, `chrome-extension://<id>/...`).
- Chrome style does not call `DoClose` (Alloy only), shows Chrome's own UI for a permission request unless `OnShowPermissionPrompt` handles it, proceeds with default handling when `CanDownload` is not handled, and takes keys through `OnPreKeyEvent` and `CefCommandHandler::OnChromeCommand` (Chrome style only).

## Options

1. **Keep Alloy tabs, one Chrome window for extensions** (before). Extensions never run on a normal page. Rejected: it is the problem.
2. **A Chrome style page per tab as a child window or native child (chosen).** Proven by the reference app on stock CEF 154. Its remaining problems (an extension popup is a window of its own, `chrome.tabs.query` sees one tab per window, no extension toolbar model) came from stock CEF; the reference app answered them with engine patches.
3. **Engine patches as the reference app has** (`engine/patches/*`: a `Browser` that owns a window's tabs, the toolbar model and popups through a C API). The best result, and a CEF and Chromium source build of Sid's own; stream C builds CEF with codecs from CEF's recipe without hosting patches. It is the way to close the limits listed under Risks.
4. **Chrome style Views window as Sid's main window.** Discards Sid's GPUI toolbar. Rejected.

## Design

### Pages (in `engine-cef`)

- `runtime_style.rs`: the process-wide style, set at start from the preference and the environment; Linux is Alloy; a Mac window that cannot lose its frame turns it off.
- macOS, `host/macos/chrome.rs`: `ChromeWindow` owns the Views `Window` and `BrowserView`: the frame comes off (style mask borderless, no shadow, not movable, `FullScreenAuxiliary`), then the view goes in and the window waits hidden. `PageHost` keeps its AppKit container, hidden, as the measuring stick: each poll the window is put over the container's rectangle in screen points as a child window (`addChildWindow:ordered:`). A page parked outside the window (a background page) stays on the screen at alpha 0 and ignores the mouse. The overlay cutout (a GPUI menu or hint drawn over the page) is a `CAShapeLayer` mask on the window's content layer with a non-opaque window, so that it shows; while it is there the page's window ignores the mouse (`ignores_mouse`), because a Views window takes the clicks in its transparent hole too, and a form of Sid's over the page (New Bookmark Folder's Create) gave its clicks to the page (2026-12-11); Stealth's capture exclusion already covers every window of the process (`host/macos/capture.rs`).
- `runtime/chrome_pages.rs` and `Engine::ensure_page`: a Chrome page starts its window and returns "not ready"; the next polls complete the `Page` when the browser has arrived (`OnBrowserCreated`).
- Popups of a page in Chrome style open as tabs without `window.opener` (changed 2026-12-07; `progress/fixes-2026-12-07.md`): CEF files a popup by the style of its opener, and the parked window of a page in Alloy style that `OnBeforePopup` used to give every popup ended in a null record and a crash (`CefBrowserInfoManager::WebContentsCreated`). Since the Notion report ("your browser is blocking popups": `window.open` returned null) the designed path is the default and `SID_CHROME_POPUPS=0` turns it off; it has never run in the real app: `OnBeforePopup` allows the popup with a client of its own and no window of ours, the opener's view delegate answers `GetDelegateForPopupBrowserView` with one of its own and `OnPopupBrowserViewCreated` wraps the popup's view in a hidden window that waits with its page until its tab is shown (`popups.rs`). Popups of a page in Alloy style keep their opener, as before.
- `client/command.rs`: `OnChromeCommand` answers the commands that make, close or choose tabs and windows (looked up by name with `cef_id_for_command_id_name`, which CEF gives for version safety): the ones Sid has go to its own shortcuts, the others are swallowed. The four `Is...` methods answer `true`, which the Rust default does not.
- Windows, `host/windows.rs`: `window_info()` asks for `RuntimeStyle::CHROME`; sizing, the region cut-out and hiding are the same HWND calls.

### Extensions

- **Install**: from the Web Store in a normal tab (Chrome style: `chrome.webstorePrivate` and Chrome's own prompt); from a CRX or an unpacked folder through `chrome://extensions` (Developer mode, Load unpacked, drop a CRX), which Settings opens in a tab.
- **"Add to Sid"**: `extensions/store_words.js` for `chromewebstore.google.com` and `chrome.google.com/webstore`, run as a Store page starts loading; not in private windows; given back for an agent.
- **Per profile**: a profile's request context is a Chrome profile of its own, so its extensions, pins and data are its own. A private window's context is off the record; Sid shows no extension UI there.
- **List, pins, manage**: read from the profile's preferences (`extensions/records.rs`), pins written to `extensions.pinned_extensions`. Sid's toolbar draws pinned buttons and the extensions menu; Settings > Extensions shows each extension and opens Chromium's manager in a tab.
- **Popup**: the extension's `default_popup` page in a small Chrome style window under the pressed button (`extensions/popup.rs`); sized by what the page tells on its console, closed by Escape, a click elsewhere or the page.
- **Password managers**: follow from Chrome style. Native messaging: Sid copies the valid host manifests that other Chromium browsers' desktop-app integrations installed into its own `NativeMessagingHosts` folder (macOS; `extensions/native_messaging.rs`).

## CEF 156 and 158

Read for what is used here (158 from branch `8127`): `cef_types_mac.h` and `cef_types_runtime.h` (same words), `CefWindowDelegate` (158 adds `OnKeyboardEvent`, API 15800, and deprecates `OnKeyEvent`; neither is used), `CefBrowserViewDelegate` (same ten methods), `CefCommandHandler` (same five), `CefBrowserProcessHandler::GetDefaultClient` (same), `chrome_child_window.cc` (macOS still returns a null parent; issue #3294 is open). Where the code touches version-sensitive API it is in few places: `host/macos/chrome.rs` and `extensions/popup.rs` (Views windows), `client/command.rs` (`OnChromeCommand`, command names), `runtime/startup.rs` (`GetDefaultClient`), `extensions/strays.rs`, and the preference names in `extensions/profile.rs`. Expected to change in a bump: `CEF_CTBT_*` and `CEF_CPAIT_*` values (the command handler's enum parameters; their values are not read), Chromium's own preferences (`extensions.settings`, `extensions.pinned_extensions`) and the profile folder layout (`Extensions` under the profile or under `Default`), and anything Chrome's UI does for a toolbar-less `TYPE_POPUP` browser (the install bubble, WebUI toolbar experiments: issues #4225 and #4287).

## Risks and what the final run must settle

1. **Child window over the page (macOS)**: focus and keys while a child window is key (Sid's window then draws as not key and `is_window_active` is false), IME, drag of a tab to another window, full screen and Spaces, a window moved or resized quickly, the hole for GPUI menus and its click-through, Stealth.
2. **Install prompt and "installed" card** in a toolbar-less `TYPE_POPUP` window: the prompt is web-modal in the page's window and shows. The card is not: Chromium hangs it on a *tabbed* window of the profile and makes one when there is none, so a Chrome window appeared beside Sid after every install (the owner's third run). Now such a window is kept invisible, its page opens as a tab of Sid's and the window is closed with the card in it (`extensions/strays.rs`; `progress/fixes-2026-12-07.md`). The reference engine patches Chromium here instead (`sid_hosting.patch`).
3. **Extension popups and `chrome.tabs`**: the popup is its own window, so `tabs.query({currentWindow: true})` returns the popup itself, and an extension that filters on `windowType: "normal"` finds no window (all of Sid's pages are popup-type windows). Popups that need the current tab (uBlock Origin Lite, Bitwarden's tab view) may show less. Content scripts, the inline autofill menu, shortcuts through the service worker and `chrome.runtime` messaging do not depend on this.
4. **Badge text, `chrome.action.onClicked`, side panels, `chrome.contextMenus` items** need Chrome's toolbar or menu: not reachable. An extension whose button has no popup page opens its details instead of acting.
5. **Windows**: never built or run; popups open as tabs without opener; extension buttons cannot open popups; `host.window_handle()` of a Views child is assumed to be the child widget's HWND.
6. **Agent**: with Chrome style an extension's content script also runs on a page the agent drives (the reference app kept the agent's tabs Alloy). The Store words are given back for the agent; extensions are not.
7. **Private windows** are an off the record context: new ground for Chrome style in this app.
8. **Switching style** needs the next launch for pages already open.
9. **Windows Chromium makes itself** (an extension opening a page on install) are shown as Chromium made them, with Chrome's own tab strip; they are not tabs of Sid's.
10. Docked DevTools (stream D) next to a Chrome page: the pane is Sid's own Alloy child view in Sid's window, the page is a child window beside it.

The way out of 2 to 4 is the reference app's engine hosting (CEF patches that give a window one normal `Browser` and expose the toolbar model), which belongs in stream C's CEF build once a run shows which of these hurt.
