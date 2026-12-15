# SID architecture

| Component | Ownership |
|---|---|
| `crates/browser-core` | Tab identity and ordering, selected tab, URL and search policy, including instant answers and tracking-parameter removal for copied links, the restorable session, and the profile model for bookmarks and visit history. |
| `crates/desktop` | GPUI windows, tab strip, toolbar, address-field editing and IME, address suggestions and commands, and the viewport used for page presentation. |
| `crates/engine-cef` | CEF initialization, subprocess dispatch, Chromium profiles, page lifetime, engine callbacks, and native page hosting. |
| `crates/mobile-bridge` | The UniFFI interface to the shared browser state and the mobile library of bookmarks and visit history. |
| `sid-harness` (its own repository, from crates.io) | The agent: the step loop, route and intake, the models, the thread, questions and grants. The plan is for it to hold the whole agent for every platform, with each browser supplying only its page and host ports and its views (`docs/agent-core.md`). |
| `apps/ios`, `apps/android` | App projects, web view lifetimes, platform events, native browser controls, and the bookmark and history screens. |

A navigation action goes from the app shell to the active engine page. Engine events update the matching tab by ID. The engine owns its navigation stack. Session restore reopens tab URLs and selects the previously active tab.

## Desktop page hosting

macOS and Windows host windowed CEF pages inside GPUI. On macOS the AppKit container sits below the toolbar, and the active browser gets native input when focus moves into the page. Windows uses the CEF bootstrap executable to provide the sandbox broker. Linux uses CEF's windowless rendering and presents BGRA frames in GPUI, with a bounded latest-frame buffer per tab. Linux still needs validation for keyboard layouts, IME, accessibility, and rendering performance. Tab drag and drop: each strip (the top strip, the sidebar's list and tiles, the collapsed sidebar, the flyout) reports where it drew every tab (`TabRects`), a drag of one tab, or of all the picked tabs, finds its place from those rectangles, and a release puts the tabs there (`Tabs::move_tabs` in browser-core, which keeps the pinned tabs in front) or, far from the strip, takes them out. Tab tear-off finds the window whose strip is under the pointer from AppKit screen positions on macOS, from GPUI window bounds on Windows and X11, and not at all on Wayland, where a released tab opens a new window; a window of its own opens with its corner at the pointer, and the pages move with the tabs without reloading. A background link starts its page parked outside the window, so the page in front stays visible. On macOS a page's popup keeps its opener: the window reserves tab ids in browser-core ahead, CEF makes the popup parked in the window under one of them, and the engine moves its view into the tab when the tab is first shown.

Desktop browser startup uses the real CEF adapter.

## Mobile

Both apps use the Rust tab model and the Rust library through generated bindings (`crates/mobile-bridge`, UniFFI): regular and private tabs, the session, bookmarks with folders, history, the reading list, settings, the address bar's rules and suggestions, the ad and tracker lists, HTTPS-first, the download list and error pages. Rust owns the order and selection of tabs and the saved state; each tab keeps its OS-managed web view until it is closed, and the app reports what the page did. The library holds bookmarks and visit history in one JSON file per app. An app records a visit when the main frame finishes loading a web page (never in a private tab), and the engine still owns back and forward history. The iOS target is universal, so one app runs on iPhone and iPad (`apps/ios`: SwiftUI, one `PageController` per tab, a share extension; see its README). Android initially uses the system WebView. iOS uses WKWebView, and blocks with `WKContentRuleList` compiled from the bridge's content-blocker JSON, where Android asks the bridge about every request. An independently bundled Android Chromium engine and a regionally entitled iOS alternative engine would each need their own adapter. AI features are desktop-only for now. The plan to bring them to the phones without a second agent is `docs/agent-core.md`.

## Releases

Cargo.lock pins CEF's Rust bindings. The SDK is matched against the version in `third_party/cef/manifest.toml`. Packaging keeps the supplied CEF copyright and license notices with the product. Validate each OS and architecture with its native toolchain before distributing.

`packaging/build.py` writes one archive per desktop OS to `target/dist/<version>/`: `SID-macos-<arch>.zip`, `SID-windows-<arch>.zip`, and `SID-linux-<arch>.tar.gz`, plus `SHA256SUMS`. On macOS it also writes `SID-macos-<arch>.dmg`, a disk image with the app and a link to Applications. Windows and Linux folders carry a `.sid-package` marker. The in-app update in `crates/desktop/src/update.rs` downloads the zip or tar.gz for the running platform (not the disk image) from the GitHub release with the matching version, checks its SHA-256 against `SHA256SUMS`, and replaces only a packaged copy when Sid restarts. The check trusts the checksum published with the release, not a signature.
