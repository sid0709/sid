# Updating the engine (CEF)

Sid's browser engine is the CEF build pinned in `third_party/cef/manifest.toml`; `Cargo.toml` pins the matching `cef` crate and `Cargo.lock` the `cef-dll-sys` that downloads and checks it. Chrome ships a security release about every two weeks, and the pin is the only thing that brings those fixes to Sid, so it is kept close to the newest stable build.

Releases do not use CEF's own build: they use a CEF that Sid builds itself so that H.264 and AAC play (`docs/cef-codecs.md`). That build trails CEF's by the day or two it takes to compile, so a bump is two jobs, not one. The pin is the version; the codec-enabled build of that version has to exist before a release can use it.

## Policy

- Look at the newest stable CEF at least every two weeks. A pin more than **one Chromium major** behind is too old (CEF's stable majors are even: 158, then 160, 162, so "one major" means the next CEF release is already out).
- `.github/workflows/cef-lag.yml` runs `packaging/cef_lag.py` every Monday and keeps one open issue labelled `cef-lag` while something is out of date. It checks the pin against CEF's index, and, when the repository variable `SID_CEF_DIST` is a release address, the codec-enabled build too: it must not be older than the pin (a release would not find its SDK) or more than two majors behind the newest stable CEF (`--codecs-max-lag`). Run it by hand with `python3 packaging/cef_lag.py` (add `--platform windows64`, `--index <saved index.json>` or `--codecs <index address or file>`).
- A bump is its own change: nothing else lands in it, so a regression points at the engine.

## Steps

1. Find the newest stable build of the pinned distribution (`minimal`) in <https://cef-builds.spotifycdn.com/index.json>, and the `cef` crate version published for it on crates.io (its build metadata names the CEF version).
2. **Build the codec-enabled CEF of that version first**, without moving the pin: `python3 packaging/cef-build/build.py --cef-version <version>` on the Mac, or the `CEF build` workflow on a self-hosted runner (`docs/cef-codecs.md`). The checkout of the build cannot change version, so start from `build.py clean` or another `--work-dir`. Publish it as the release `cef-<version>-codecs`. The script's patch step is CEF's own: a patch of Chromium that no longer applies stops `automate-git.py` and names the patch. When `packaging/cef-build/engine/` holds patches of Sid's own, port them to the new version first (`docs/engine-patches.md`); the script's `check` stage runs `engine/check_patches.py` before anything big is downloaded and stops when one does not fit.
3. In `third_party/cef/manifest.toml` set `version`. In the workspace `Cargo.toml` set the `cef` requirement (`=` pinned), then `cargo update -p cef -p cef-dll-sys`. `CHROMIUM_VERSION` and `CEF_VERSION` in `crates/desktop/src/pages/mod.rs` (Settings > About and Diagnostics) also name the engine's version and nothing checks them, so set them too. The Chrome presets in `USER_AGENTS` (`crates/browser-core/src/preferences.rs`) carry a Chrome major as well, but a profile stores the chosen user agent as text and the privacy page recognises its preset by exact match, so do not edit them without changing that match. In the same change set the repository variable `SID_CEF_DIST` to the new release's address (`https://github.com/<owner>/<repo>/releases/download/cef-<version>-codecs`).
4. Build once so `cef-dll-sys` downloads and checks the archive, or point `CEF_PATH` at an SDK you already have (cargo rebuilds everything above `cef-dll-sys` when `CEF_PATH` changes between builds). For a release-like build take the codec-enabled SDK: `CEF_PATH=~/sid-shell-cef/<version>-codecs/cef_macos_aarch64`.
5. `cargo check -p engine-cef`: the binding crate changes between majors, so expect a few signature fixes.
6. `python3 packaging/build.py` (add `--cef-dist ~/sid-shell-cef/<version>-codecs` for the codec-enabled one) and the smoke checks below, on macOS and, when a machine is at hand, Windows and Linux.
7. Tag a release; the in-app update (Settings > About) delivers it.

## How the move to 158 was done (2026-12-06)

The first bump with these steps, from CEF 156.0.31 (Chromium 156.0.8078.100) to CEF 158.0.7 (Chromium 158.0.8127.108, CEF branch 8127, commit `8900448`):

- `manifest.toml` `version = "158.0.7"`; `Cargo.toml` `cef = "=158.1.0"` (the crate version `158.1.0+158.0.7`); `cargo update -p cef -p cef-dll-sys`, which moved both to `158.1.0+158.0.7`.
- `CHROMIUM_VERSION = "158.0.8127.108"` and `CEF_VERSION = "158.0.7"` in `pages/mod.rs`.
- The SDK was fetched once into `~/sid-shell-cef/158.0.7/cef_macos_aarch64` (by `download-cef`: the `minimal` archive with its `Release` folder renamed, the framework at the top, then `include`, `libcef_dll`, `cmake`, `CMakeLists.txt`, `CREDITS.html` and an `archive.json` with the name and sha1 from the index) and every cargo command in the work since has run with `CEF_PATH` pointing at it. A different `CEF_PATH` recompiles every crate above `cef-dll-sys`.
- The shipped framework there is CEF's own, without H.264 and AAC. The codec-enabled build of the same version comes later from `docs/cef-codecs.md`; the layout it installs is the same, so `CEF_PATH` can point at either.

## Smoke checks after a bump

Nothing here can be unit-tested, because it is Chromium's behaviour inside CEF.

- Open a tab, load an HTTPS site, back and forward, reload.
- Sign in on a test site and answer the save prompt; a login or payment popup keeps `window.opener`.
- Download a file and one flagged as a program.
- Open a PDF and a video; play a media tab and pause it from the toolbar.
- Settings > About > Media codecs: with the codec-enabled engine H.264 video and AAC audio say Supported; play one MP4 and one M4A.
- Run the agent once from the panel.
- DevTools opens; an extension from the Web Store window installs.
- Quit and start again: the session restores.
