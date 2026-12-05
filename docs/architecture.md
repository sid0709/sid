# SID architecture

| Component | Ownership |
|---|---|
| `crates/browser-core` | Tab identity and ordering, selected tab, URL and search policy, including instant answers and tracking-parameter removal for copied links, and the restorable session. |
| `crates/desktop` | GPUI windows, tab strip, toolbar, address-field editing and IME, address suggestions and commands, and the viewport used for page presentation. |
| `crates/engine-cef` | CEF initialization, subprocess dispatch, Chromium profiles, page lifetime, engine callbacks, and native page hosting. |
| `crates/mobile-bridge` | The UniFFI interface to the shared browser state. |
| `apps/ios`, `apps/android` | App projects, web view lifetimes, platform events, and native browser controls. |

A navigation action goes from the app shell to the active engine page. Engine events update the matching tab by ID. The engine owns its navigation stack. Session restore reopens tab URLs and selects the previously active tab.

## Desktop page hosting

macOS and Windows host windowed CEF pages inside GPUI. On macOS the AppKit container sits below the toolbar, and the active browser gets native input when focus moves into the page. Windows uses the CEF bootstrap executable to provide the sandbox broker. Linux uses CEF's windowless rendering and presents BGRA frames in GPUI, with a bounded latest-frame buffer per tab. Linux still needs validation for keyboard layouts, IME, accessibility, and rendering performance. Tab tear-off finds the window under the pointer from AppKit screen positions on macOS, from GPUI window bounds on Windows and X11, and not at all on Wayland, where a released tab opens a new window. A background link starts its page parked outside the window, so the page in front stays visible. On macOS a page's popup keeps its opener: the window reserves tab ids in browser-core ahead, CEF makes the popup parked in the window under one of them, and the engine moves its view into the tab when the tab is first shown.

The original synthetic benchmark is available as the `render_probe` example. Desktop browser startup uses the real CEF adapter.

## Mobile

Both apps use the Rust tab model through generated bindings. Each tab keeps its OS-managed web view until it is closed. Android initially uses the system WebView. iOS uses WKWebView. An independently bundled Android Chromium engine and a regionally entitled iOS alternative engine would each need their own adapter.

## Releases

Cargo.lock pins CEF's Rust bindings. The SDK is matched against the version in `third_party/cef/manifest.toml`. Packaging keeps the supplied CEF copyright and license notices with the product. Validate each OS and architecture with its native toolchain before distributing.
