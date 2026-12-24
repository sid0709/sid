# SID

SID is a tabbed browser with a shared Rust core. The desktop app combines GPUI with Chromium Embedded Framework (CEF). Android uses the Chromium-based system WebView. iOS uses WebKit.

The browser supports address and search input, tab creation, switching and closing, back and forward, reload and stop, and restoring open tabs and the selected tab. Chromium owns live page history, cookies, and browsing data on desktop. The Android and iOS apps let their system engines manage page data, and keep bookmarks and visit history in a `library.json` file through the shared Rust core.

## Build desktop

Install the Rust toolchain in `rust-toolchain.toml`, Python 3, CMake, Ninja, and your platform's native compiler. Cargo fetches and verifies the pinned CEF SDK on the first build. An existing matching SDK can be selected with `--cef-sdk`.

```sh
python3 packaging/build.py
```

| OS | Launch |
|---|---|
| macOS | Open `target/SID.app`, or open `target/dist/<version>/SID-macos-<arch>.dmg` and drag Sid onto Applications. The builder includes the framework and helper apps and verifies the signature: ad hoc, or with `SID_SIGN_IDENTITY` set to a Developer ID Application identity, signed with the hardened runtime and the helpers' entitlements (`packaging/macos/entitlements.py`). With `SID_NOTARY_PROFILE` also set to a `notarytool` keychain profile, the app is notarized and stapled. |
| Windows | Run `target/SID-windows/SID.exe`. The package uses CEF's Windows executable to provide its Chromium sandbox broker. |
| Linux | Run `target/SID-linux/sid`. The folder carries the CEF runtime files next to the executable. Use a graphical Wayland or X11 session with Chromium's sandbox available. |

On Linux install your distribution's GPUI dependencies for X11/Wayland, Vulkan, ALSA, fontconfig, and xkbcommon, plus the shared libraries required by CEF. On Windows install the MSVC developer tools and Windows SDK. On macOS install Xcode and its Metal toolchain.

Each build also writes release archives to `target/dist/<version>/`: `SID-macos-<arch>.dmg` (drag Sid onto Applications), `SID-macos-<arch>.zip`, `SID-windows-<arch>.zip` and `SID-linux-<arch>.tar.gz`, plus `SHA256SUMS`. The in-app updater installs the zip; the disk image is for installing by hand. A release of Sid for the Mac is one command on the owner's Mac, `packaging/release-mac.sh`: it tags the version, builds, signs and notarizes it, and publishes it with its changelog (`changelog.json`, written by people: `docs/changelog.md`) on <https://helpmesid.com/downloads/> and <https://helpmesid.com/changelog/>; `docs/release.md` has the steps. Packaged builds look for a newer release there (**Settings > About**), check its Ed25519 signature (`SHA256SUMS.sig`) against the release key built into them, and install it when Sid quits. A build made without `SID_UPDATE_PUBLIC_KEY` checks no signature, and About says so. Development builds are never replaced.

Set `SID_DATA_DIR` to use a separate desktop profile for testing. The app stores session state and Chromium data under that directory. A first run starts with the start page and an empty library; set `SID_DEMO=1` for that run to get sample tabs and bookmarks instead. Visit history keeps 10,000 pages in `history.jsonl` beside each profile's `browser.json`. Desktop keyboard shortcuts include the platform modifier with **L** for the address bar, **T** for a new tab, **W** to close a tab, **R** to reload (with **Shift** to skip the cache), **P** to print, **1**–**8** for a tab by its place and **9** for the last tab, and **comma** for Settings (`sid://settings`). Use **Ctrl+Tab** to cycle tabs. Long press or right-click Back or Forward for the list of pages that way.

### The `sid` command

`sid` drives Sid from scripts, tests, CI and AI agents, in the way Playwright's command drives its browser, except that **Sid is the only browser that runs**: it never starts or downloads Chrome or Chromium. `brew install --cask sid` puts it on your PATH on macOS, and the Linux packages install `/usr/bin/sid`.

```sh
sid launch -- npm test         # a clean Sid for one command; its exit code is the command's
sid launch --cdp -- node t.js  # plus DevTools for Playwright's connectOverCDP (SID_CDP_URL)
sid open example.com && sid read --json   # the Sid you use, once you allowed the program
```

`docs/cli.md` is the guide: launching a Sid of its own, the JSON and exit-code contract, recipes for Node, Python, Playwright (attach only) and MCP agents, and what is not built yet (headless mode, Windows).

### Built-in desktop pages

Open the browser menu and select **Settings**, or enter `sid://settings`. Settings are saved for the active profile, except the agent's models and key, which every window shares. **About Sid** in Settings shows build details. `sid://extensions` lists extensions registered in the embedded Chromium profile. History, bookmarks, downloads and graphics information have their own addresses.

Sid recognizes desktop Chrome WebUI addresses and aliases. It renders its own pages for features exposed by the app or CEF. Chrome-only interfaces and crash or hang commands have informational pages.

### Agent settings

Open **Settings > You and the Agent** (`sid://settings/agent`) to paste an OpenRouter or OpenAI key and choose the agent's models. Sid checks a pasted key with its provider once, then keeps it in the system's credential store (Windows Credential Manager, the macOS Keychain or the Linux keyring), one for each data directory (the one `SID_DATA_DIR` sets has its own). A key that an earlier Sid wrote in plain text to `.env` in that directory is moved there at the next launch and taken out of the file; an earlier Sid no longer finds it. `OPENROUTER_API_KEY` and `OPENAI_API_KEY` in the environment come first, then a line written to that `.env` by hand. When both providers have a key, Sid uses OpenRouter.

To run the agent on a Claude or ChatGPT plan you already pay for, instead of a key, install Claude Code (`claude`) or Codex (`codex`) and sign it in from a terminal (`claude auth login`, `codex login`). Then press **Use this plan** under **Claude or ChatGPT plan** on the same page. Sid starts that program for each model call, with no tools, no settings of yours and no session kept, in a folder of its own, so the sign-in stays with the program: Sid never reads or keeps the plan's token. A model server of your own, when set, still takes every call. On a plan the model lists show only that company's models, and **Thinking effort** (low to max for Claude) sets how hard the driving model thinks before each step. A key kept beside the plan does the checks of the screen (TypeSafe's Jev on OpenRouter), a second each, where a program started for every call takes seconds; with no key, the plan's program checks too. On a plan the web search, pictures and the stronger model for a stuck step are off, as they need an OpenRouter or OpenAI key. Each call starts a program, so a step takes a few seconds longer than it does on a key. The plan's own limits apply, and so do Anthropic's and OpenAI's terms for their programs: read them before you rely on this, as Sid does not decide them. Only the Claude Code path has been run against its program; the Codex one is written from OpenAI's documentation.

While the agent waits for a model, the panel's header says for how long, and Stop is heard at once. A model that does not answer is not asked the same way again: the step goes to the stronger model when one is set (OpenRouter), and otherwise ends with a plain account of what happened.

The model choices are kept in `agent.json` in the same directory and apply to every window. The first launch that keeps them there takes the choices of the last used profile, and the keys and model of an earlier `agent.toml` (from the working directory, the checkout or the data directory); that file is not read again and may be deleted.

The Agent Panel uses `sid-harness` and sends your prompt and the current page's observation to the selected provider. Each run's task, steps and pictures are kept under `runs` in the data directory.

## Build mobile

**iOS** requires Xcode and the applicable Rust target. Run `apps/ios/prepare.sh simulator` for the host's simulator architecture, or `apps/ios/prepare.sh device` for arm64. Open `apps/ios/SID.xcodeproj` and choose the matching destination. Device builds need your normal Xcode signing configuration. The app is universal and runs on iPhone and iPad.

**Android** requires JDK 17, Gradle compatible with AGP 8.11, Android SDK 35, the NDK, and `cargo-ndk`. Install the Rust targets for the ABIs you build. Run `apps/android/prepare.sh arm64-v8a` for a typical device or `apps/android/prepare.sh x86_64` for an x86-64 emulator, then run `gradle -p apps/android :app:assembleDebug`. Bookmarks and history are kept in `library.json` in the app's files folder.

## Development

```sh
cargo test --locked -p browser-core -p mobile-bridge -p memory-vault -p proxy-relay
cargo fmt --all -- --check
cargo clippy --locked -p browser-core -p mobile-bridge -p memory-vault -p proxy-relay --all-targets -- -D warnings
cargo check --locked -p engine-cef --features check-only
```

Run these on your own machine before a commit. [CI](.github/workflows/ci.yml) only checks that the code compiles (`cargo check` of the desktop app, one Ubuntu job, for pull requests into `main` only); it does not run the commands above, and it builds and publishes nothing. The signed Mac app is built and notarized on the maintainer's Mac and served from <https://helpmesid.com/downloads/> ([`docs/release.md`](docs/release.md)). [`docs/cef-update.md`](docs/cef-update.md) says how the browser engine is kept current.

Performance suites run the packaged Sid app. One command builds that app, then runs cold startup, warm startup, Speedometer 3.1, MotionMark 1.3.1, and JetStream 3.0. Each suite lives in its own folder under `benches/` and records the display refresh rate. Leave the Sid window in front while a page suite is running. Results go to `target/sid-bench/report.json`.

```sh
cargo run -p sid-bench --release
cargo run -p sid-bench --release -- startup-cold
cargo run -p sid-bench --release -- --no-build motionmark
```

See [the architecture](docs/architecture.md) for page ownership and [the feasibility notes](docs/FEASIBILITY.md) for how the desktop window hosts a page.
