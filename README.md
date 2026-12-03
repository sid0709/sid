# SID

SID is a tabbed browser with a shared Rust core. The desktop app combines GPUI with Chromium Embedded Framework (CEF). Android uses the Chromium-based system WebView. iOS uses WebKit.

The browser supports address and search input, tab creation, switching and closing, back and forward, reload and stop, and restoring open tabs and the selected tab. Chromium owns live page history, cookies, and browsing data on desktop. The Android and iOS apps let their system engines manage page data.

## Build desktop

Install the Rust toolchain in `rust-toolchain.toml`, Python 3, CMake, Ninja, and your platform's native compiler. Cargo fetches and verifies the pinned CEF SDK on the first build. An existing matching SDK can be selected with `--cef-sdk`.

```sh
python3 packaging/build.py
```

| OS | Launch |
|---|---|
| macOS | Open `target/SID.app`. The builder includes the framework and helper apps and verifies the ad-hoc signature. |
| Windows | Run `target/SID-windows/SID.exe`. The package uses CEF's Windows executable to provide its Chromium sandbox broker. |
| Linux | Run `target/release/sid` from its directory with the accompanying CEF runtime files. Use a graphical Wayland or X11 session with Chromium's sandbox available. |

On Linux install your distribution's GPUI dependencies for X11/Wayland, Vulkan, ALSA, fontconfig, and xkbcommon, plus the shared libraries required by CEF. On Windows install the MSVC developer tools and Windows SDK. On macOS install Xcode and its Metal toolchain.

Set `SID_DATA_DIR` to use a separate desktop profile for testing. The app stores session state and Chromium data under that directory. Desktop keyboard shortcuts include the platform modifier with **L** for the address bar, **T** for a new tab, **W** to close a tab, **R** to reload, and **comma** for Settings (`sid://settings`). Use **Ctrl+Tab** to cycle tabs.

### Built-in desktop pages

Open the browser menu and select **Settings**, or enter `sid://settings`. Settings are saved for the active profile. `sid://about` is the searchable directory, `sid://version` and `sid://versions` show build details, and `sid://extensions` lists extensions registered in the embedded Chromium profile. History, bookmarks, downloads and graphics information have their own addresses.

The directory covers desktop Chrome WebUI addresses and aliases. Sid renders its own pages for features exposed by the app or CEF. Chrome-only interfaces and crash or hang commands have informational entries.

### Agent Panel configuration

Copy `copy.agent.toml` to `agent.toml` in the project directory. Sid finds it when launched from the project directory or from an app built inside the checkout, including `target/SID.app` opened in Finder. The template is safe to commit and Git ignores `agent.toml`. Click **Settings** in the Agent Panel to create and reveal the file Sid uses. An app installed outside the checkout uses Sid’s data directory by default (`~/Library/Application Support/SID` on macOS, or the directory set by `SID_DATA_DIR`). Sid reads the file each time you start a task.

```toml
openrouter_api_key = ""
openai_api_key = ""
sid_agent_model = ""
# provider = "openai"  # or "openrouter"
```

Fill in either API key. If both are set, Sid defaults to OpenRouter unless you select a `provider`. Leave the model empty to use GPT-4.1 mini, or enter a model ID for your provider that supports vision and structured output. The existing `OPENROUTER_API_KEY`, `OPENAI_API_KEY`, and `SID_AGENT_MODEL` environment variables override the matching settings when set. The Agent Panel uses `sid-harness` and sends your prompt and the current page’s observation to the selected provider.

## Build mobile

**iOS** requires Xcode and the applicable Rust target. Run `apps/ios/prepare.sh simulator` for the host's simulator architecture, or `apps/ios/prepare.sh device` for arm64. Open `apps/ios/SID.xcodeproj` and choose the matching destination. Device builds need your normal Xcode signing configuration.

**Android** requires JDK 17, Gradle compatible with AGP 8.11, Android SDK 35, the NDK, and `cargo-ndk`. Install the Rust targets for the ABIs you build. Run `apps/android/prepare.sh arm64-v8a` for a typical device or `apps/android/prepare.sh x86_64` for an x86-64 emulator, then run `gradle -p apps/android :app:assembleDebug`.

## Development

```sh
cargo test --locked -p browser-core -p mobile-bridge
cargo fmt --all -- --check
cargo clippy --locked -p browser-core -p mobile-bridge --all-targets -- -D warnings
```

Run the historical feasibility example with `cargo run -p desktop --example render_probe`. See [the architecture](docs/architecture.md) for page ownership and [the feasibility notes](docs/FEASIBILITY.md) for the original probe.
