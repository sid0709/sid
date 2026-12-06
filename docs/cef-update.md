# Updating the engine (CEF)

Sid's browser engine is the CEF build pinned in `third_party/cef/manifest.toml`; `Cargo.toml` pins the matching `cef` crate and `Cargo.lock` the `cef-dll-sys` that downloads and checks it. Chrome ships a security release about every two weeks, and the pin is the only thing that brings those fixes to Sid, so it is kept close to the newest stable build.

## Policy

- Look at the newest stable CEF at least every two weeks. A pin more than **one Chromium major** behind is too old.
- `.github/workflows/cef-lag.yml` runs `packaging/cef_lag.py` every Monday and keeps one open issue labelled `cef-lag` while the pin is too old. Run it by hand with `python3 packaging/cef_lag.py` (add `--platform windows64` or `--index <saved index.json>` as needed).
- A bump is its own change: nothing else lands in it, so a regression points at the engine.

## Steps

1. Find the newest stable build of the pinned distribution (`minimal`) in <https://cef-builds.spotifycdn.com/index.json>, and the `cef` crate version published for it on crates.io (its build metadata names the CEF version).
2. In `third_party/cef/manifest.toml` set `version`. In the workspace `Cargo.toml` set the `cef` requirement (`=` pinned), then `cargo update -p cef -p cef-dll-sys`. `CHROMIUM_VERSION` and `CEF_VERSION` in `crates/desktop/src/pages/mod.rs` (Settings > About and Diagnostics) also name the engine's version and nothing checks them, so set them too. The Chrome presets in `USER_AGENTS` (`crates/browser-core/src/preferences.rs`) carry a Chrome major as well, but a profile stores the chosen user agent as text and the privacy page recognises its preset by exact match, so do not edit them without changing that match.
3. Build once so `cef-dll-sys` downloads and checks the archive, or point `CEF_PATH` at an SDK you already have (cargo rebuilds everything above `cef-dll-sys` when `CEF_PATH` changes between builds).
4. `cargo check -p engine-cef`: the binding crate changes between majors, so expect a few signature fixes.
5. `python3 packaging/build.py` and the smoke checks below, on macOS and, when a machine is at hand, Windows and Linux.
6. Tag a release; the in-app update (Settings > About) delivers it.

## Smoke checks after a bump

Nothing here can be unit-tested, because it is Chromium's behaviour inside CEF.

- Open a tab, load an HTTPS site, back and forward, reload.
- Sign in on a test site and answer the save prompt; a login or payment popup keeps `window.opener`.
- Download a file and one flagged as a program.
- Open a PDF and a video; play a media tab and pause it from the toolbar.
- Run the agent once from the panel.
- DevTools opens; an extension from the Web Store window installs.
- Quit and start again: the session restores.
