# CEF with H.264 and AAC

Sid's engine is CEF, Chromium inside a framework. CEF's public builds leave out the decoders for H.264 video and AAC audio, so a page that plays an MP4 file, most news videos and many streaming sites shows an error instead. This page says why, what Sid does about it, how to build the engine it needs on this Mac, how to host and switch to it, and how to check the result. The scripts are in `packaging/cef-build/`; nothing here has been run as a build yet (the owner starts it at the very end), only its `--dry-run` and its tests.

## Why, and who is responsible

- Chromium decodes media with FFmpeg. A build made with the default branding (`ffmpeg_branding=Chromium`) compiles in only the royalty-free codecs: VP8, VP9, AV1, Opus, Vorbis, FLAC, MP3. H.264 and AAC are in Chrome's own builds because Google has the licences. The arguments `proprietary_codecs=true ffmpeg_branding=Chrome` compile the other decoders in. CEF's builds on the Spotify CDN do not set them. Checked on CEF 158.0.7 for macOS: the framework's FFmpeg holds none of the decoders' own strings (`nal_length_size`, `is_avc`, `dual_mono_mode`), which is what `build.py`'s self-check looks for.
- H.264 (AVC) and AAC are covered by patents, licensed through patent pools (run today by Via LA, the 2023 merger of MPEG LA and Via Licensing). Whoever publishes a build that decodes them is the one who has to deal with those licences, not the people who use it. The owner decided on 2026-12-06 to publish with the codecs and to take that on. This is not legal advice; ask a lawyer about the pools' terms for a browser, which are not the same as for a video service.
- FFmpeg is licensed under the LGPL 2.1 or later. In a CEF framework it is linked in statically, which the LGPL allows for a program that is not open source only if a person can replace the library (it asks for the means to relink). Electron avoids the question by building FFmpeg as a separate `libffmpeg` library; CEF does not. This is an open question for the owner and a lawyer, not something the scripts settle. `THIRD_PARTY.md` and `CEF/CODECS.txt` in each package say what is inside and where FFmpeg's source is.

## What is covered, and what is not

| | |
|---|---|
| H.264 video, AAC audio | Yes. MP4, M4A and MOV files, and MSE streams that use them. On macOS Chromium's usual path decodes H.264 on the GPU through VideoToolbox. |
| VP9, AV1, Opus, MP3 | Already in every Chromium build; unchanged. |
| H.265 (HEVC) | Not a goal. With `proprietary_codecs` Chromium may also hand HEVC to the operating system's hardware decoder where there is one; Sid does not test for it and the Media codecs page does not list it. |
| DRM (Widevine) | **No.** CEF forces `enable_widevine=true` so that its own code builds, but the Widevine CDM itself is Google's binary and needs an agreement with Google, which Sid does not have. Netflix, Disney+ and the like will not play; `Settings > About > Media codecs` says so on its last row. |

## What Sid needs from the build

- `third_party/cef/manifest.toml` names the one CEF version (`158.0.7`). Everything else is derived: `packaging/cef-build/build.py` reads CEF's index to find the commit (`8900448`), the Chromium version (`158.0.8127.108`) and the CEF branch (`8127`), the way the archive name `cef_binary_158.0.7+g8900448+chromium-158.0.8127.108_macosarm64_minimal.tar.bz2` spells them. `--cef-version` overrides the manifest.
- The Rust side (`cef` 158.1.0, `cef-dll-sys`) is unchanged: it takes the SDK from `CEF_PATH`, or downloads it from `CEF_DOWNLOAD_URL`. The result of the build is an SDK in exactly the layout `download-cef` makes, so no crate changes.

## How to build it on this Mac

The Mac: Apple M1 Pro, 8 cores, 16 GB of memory, about 170 GiB free. `python3 packaging/cef-build/build.py --dry-run` prints every step and command first; read it.

```sh
python3 packaging/cef-build/build.py --dry-run      # nothing runs; the checks of this Mac are real
python3 packaging/cef-build/build.py                # the official profile: PGO and ThinLTO
python3 packaging/cef-build/build.py --status       # from another terminal: where it is
```

Before starting: nothing else should be building or running (the build takes the whole Mac for most of a day, so the owner's own run of the app waits), the Mac must be plugged in, and there must be room. This repository's own `target/debug` is about 47 GB: delete that folder to make room, but not the whole of `target/`, because `.cargo/config.toml` points the `sid-harness` patch at `target/sid-harness-release.*` and every cargo command fails without it. Empty the Trash, and look at `tmutil listlocalsnapshots /` too: local Time Machine snapshots hold space that Finder does not show as free.

Do not install macOS, Xcode or Command Line Tools updates while it runs: Chromium stamps Xcode's build into every compile command, and an update means compiling everything again (the script stops you if Xcode changed since the folder was made; `--adopt-xcode` accepts it). Close other apps. The script wraps itself in `caffeinate`, so the Mac stays awake, and it can be stopped with Ctrl-C and started again: it goes on where it was (`gclient sync` and ninja are incremental).

### The stages

| Stage | What it does |
|---|---|
| `preflight` | Disk (150 GiB for official, 110 for fast), memory and swap, Xcode and its SDK against what Chromium 158 needs (SDK 15 or newer; read from Chromium's own build files at the pinned tag), the compiler runs, no other build running, power, the network. Prints the plan. |
| `check` | Before anything big is downloaded: `engine/check_patches.py` asks whether Sid's engine patches fit this CEF and Chromium (only when there are patches and a checker; `--skip-check` leaves it out). See "Sid's own changes to the engine". |
| `tools` | `git clone` of `depot_tools` and CEF's `automate-git.py` of the pinned branch (its sha256 is recorded; `--automate-sha256` pins it). |
| `update` | `automate-git.py --branch=8127 --checkout=8900448 --arm64-build --no-chromium-history --with-pgo-profiles`: CEF at the commit, Chromium at its tag without the history behind it (30 GB, not 110). |
| `sync` | `gclient sync --nohooks --no-history`, then `gclient runhooks` (toolchain, PGO profile). Repeats a failed network step. |
| `engine` | Sid's own changes, when there are any: takes back the patches that changed since they went in, copies Sid's new files into the Chromium tree and puts its patches into CEF's patch list, after CEF's own. Does nothing when `packaging/cef-build/engine/` holds no patches or files. |
| `configure` | CEF's own `tools/gclient_hook.py` (its patches and `gn gen`), with `GN_DEFINES` below; then the ThinLTO thread limit (see below). Stops if the PGO profile did not arrive. |
| `build` | `autoninja -j <jobs> -C out/Release_GN_arm64 cefclient`. `cefclient` is the target CEF's own distribution is made from. |
| `distrib` | CEF's `make_distrib.py --minimal --no-symbols --no-docs`, with `CEF_ARCHIVE_FORMAT=tar.bz2`: the same archive name and kind Spotify publishes. |
| `install` | Unpacks it and lays it out as `download-cef` does into `~/sid-shell-cef/158.0.7-codecs/cef_macos_aarch64`, writes `archive.json`, keeps the archive beside it with `index-macosarm64.json` and `sid-build.json`. |
| `verify` | The self-check: layout, `archive.json` and its sha1, `include/cef_version.h`, the framework's version, decoder strings (a hint), `args.gn` has the codec arguments. |

Afterwards: `export CEF_PATH=$HOME/sid-shell-cef/158.0.7-codecs/cef_macos_aarch64`, then `python3 packaging/build.py` (or `--cef-dist ~/sid-shell-cef/158.0.7-codecs`). Cargo rebuilds everything above `cef-dll-sys` when `CEF_PATH` changes.

### Sid's own changes to the engine (`packaging/cef-build/engine/`)

The same build can carry patches of Sid's own to Chromium and CEF (fingerprint protection, extension fidelity: stream P, `docs/engine-patches.md`). The script takes them from one folder in the layout of the reference app's engine, and a folder without patches or files changes nothing:

| In `engine/` | What the script does with it |
|---|---|
| `patches/<part>/chromium/*.patch`, `patches/<part>/cef/*.patch` | `<part>` is `common` or the system (`macos`, `windows`, `linux`). Copied to `chromium/src/cef/patch/patches/sid_<kind>_<name>.patch` and listed in CEF's `patch.cfg` after CEF's own patches, so that CEF's patcher applies them when `configure` runs it. A patch that changed since it went in, or that touches a file CEF's own patches touch, is taken back first (`git apply --reverse`) and applied again (the reference app's note of 2026-11-05). A name is in one place only. |
| `src/<part>/<path in the tree>` | New files, copied into `chromium/src` as they are (and only when they differ, so ninja does not compile an unchanged file again). |
| `include/` | Headers the app and the engine share, copied to `chromium/src/cef/libcef/browser/sid/`. |
| `REVISION` | A number raised on every change; kept in `sid-build.json` and in `CEF/CODECS.txt`. |
| `check_patches.py` | Run by the `check` stage as `check_patches.py --cef-version <full> --system <os>`; exit 0 when every patch fits. |
| `hooks.py` (optional) | `before(ctx, stage, say)` and `after(ctx, stage, say)`, called around every stage, for anything the layout above does not cover. |

A change in the folder changes the fingerprint of `check`, `engine`, `configure`, `build` and the stages after them, so running the script again redoes exactly those: the checkout is not downloaded again and ninja compiles what the change touched. `--compile-first` builds the object files of Sid's own C++ (and of the files its patches change) before the rest, so that a patch that no longer fits fails minutes into the build, not hours; it is off by default because the reference app once saw a build compile everything twice with it, for a reason not found. `--engine-dir` points the script at another folder. To add a stage of your own, put its name in `STAGES` in `build.py` and give it a branch in `run_stage` and `describe_stage`.

### The GN arguments, and the pitfalls each avoids

Official profile: `is_official_build=true chrome_pgo_phase=2 use_thin_lto=true is_debug=false dcheck_always_on=false proprietary_codecs=true ffmpeg_branding=Chrome symbol_level=0 blink_symbol_level=0 v8_symbol_level=0 treat_warnings_as_errors=false use_siso=false enable_dsyms=false`. CEF adds `is_component_build=false`, the CPU, its required Widevine hooks and `disable_fieldtrial_testing_config=true` in an official build.

| Argument | Why |
|---|---|
| `is_official_build`, `chrome_pgo_phase=2`, `use_thin_lto` | What makes Chrome fast: profile-guided optimization with the profile Google publishes, and link-time optimization. `--with-pgo-profiles` downloads the profile at sync. |
| `proprietary_codecs`, `ffmpeg_branding=Chrome` | The point of all this. |
| `symbol_level=0` and the blink and v8 ones | No debug information: smaller, faster to link. Crashes of Chromium's own code cannot be symbolicated; Sid's crash reports are about Sid's code. |
| `dcheck_always_on=false` | A build that is not official keeps Chromium's debug checks, and this embedder then aborts at launch in PartitionAlloc (the reference app's note of 2026-11-03). Also PGO profiles are made without them. |
| `use_siso=false` | depot_tools builds with Siso unless told not to and refuses a folder that Ninja has touched ("Run gn clean before switching from ninja to siso"). |
| `treat_warnings_as_errors=false` | Xcode 27.2's SDK is newer than the SDK Chromium's bots use (27.0); a new warning must not end a build at hour 10. |
| `enable_dsyms=false` | No dSYM: 8 GB and a slow step less, and nothing to symbolicate with `symbol_level=0` anyway. |
| `disable_fieldtrial_testing_config=true` (fast profile; CEF does it for official) | A non-official build applies Chromium's test experiments; one of them renames the helper apps Chromium looks for and the GPU process cannot start (the reference app's note of 2026-11-04). |

The fast profile is `is_official_build=false`, no PGO, no LTO, `concurrent_links` from the memory. It runs perhaps 10 to 20 percent slower than the official one (an estimate: Chromium's own comparison is not at hand).

### Memory plan for 16 GB

Chromium wants 32 GB or more for an official build (its own build files ask 20 GB for one ThinLTO link on a Mac and reserve 10 GB). On 16 GB the script chooses, by rules of thumb and not measurements:

- `ninja -j 6` (jobs = (memory - 4 GB) / 2, at most cores + 2): a Blink compile takes about 2 GB. `--jobs N` overrides, `--low-memory` lowers it to 4.
- ThinLTO link threads 4 (`--thinlto-jobs N`; `all` is Chromium's own). Chromium 158 hard-codes `-Wl,--thinlto-jobs=all` in `build/config/compiler/BUILD.gn` and has no GN argument for it, so the script changes that one line in the checkout (and puts it back before CEF's patcher runs again). If Chromium moves the line, the script says so and the link uses all threads.
- With ThinLTO the link pool is Chromium's own: one link at a time (GN refuses an explicit `concurrent_links` with ThinLTO).

Expect the link to swap. Do not trust the numbers: look at `--status` and Activity Monitor during the link, and if the Mac stops answering, the fast profile is the answer.

## Time and space, honestly

Not measured on this Mac. The reference app's own log (`sid-browser/engine/README.md`) has a full official build at about 8 hours (47,000 objects in 7 hours over two runs, then a 47-minute link) on a machine with 32 GB or more and more cores; the same page puts a build that follows a small change at minutes.

| | This Mac (8 cores, 16 GB), estimate |
|---|---|
| Download and sync (first time) | 30 to 90 minutes, about 30 GB on disk |
| Compile, about 47,000 steps at `-j 6` | 10 to 16 hours |
| Link: official / fast | 1.5 to 3 hours with swapping / 15 minutes |
| Whole run | one night and one day: 12 to 20 hours either way |
| Disk at the peak (the link) | official about 150 GiB, fast about 110 GiB; `python3 packaging/cef-build/build.py clean` gives it back, the result is about 1 GB |

A build that loses files is not nearly done: deleting parts of `out/` to make room turns a 13-step build into 13,000 steps (the reference app's note). Make room somewhere else.

## If the official link fails

The link is the risky step on 16 GB. In order of cost:

1. Run the same command again: a link killed by the system leaves everything compiled, and the retry takes the link alone.
2. `--thinlto-jobs 2` (slower, lighter), after quitting everything else; `--low-memory` does that and fewer compile jobs.
3. `--profile fast`. It is a different set of arguments, so every object is compiled again (the same 12 to 20 hours). The script refuses to switch profiles in a work folder without `--force`.
4. Build the official profile on a machine with 32 GB or more (`.github/workflows/cef-build.yml` runs the same script on a self-hosted runner and publishes the result), and use it here through `--cef-dist`.
5. Untested middle way: `--gn-define use_thin_lto=false` with the official profile keeps PGO and Chrome's other optimizations without the memory-hungry link.

## Hosting it, switching to it, checking it

The result is an SDK folder. Three ways to use it:

- On this Mac: `CEF_PATH=~/sid-shell-cef/158.0.7-codecs/cef_macos_aarch64`, or `python3 packaging/build.py --cef-dist ~/sid-shell-cef/158.0.7-codecs` (the SDK, or the folder around it).
- For releases: publish the archives and an `index.json` as a GitHub release, `cef-158.0.7-codecs` (`.github/workflows/cef-build.yml` does it; `build.py merge-index` joins the per-platform `index-*.json`). `cef-dll-sys` reads `CEF_DOWNLOAD_URL/index.json` and `CEF_DOWNLOAD_URL/<archive name>`, so the repository variable `SID_CEF_DIST=https://github.com/<owner>/<repo>/releases/download/cef-158.0.7-codecs` is the whole switch: `packaging/build.py` passes it on, and the release job does too. The index must have every platform key (`macosarm64`, `macosx64`, `windows64`, `windowsarm64`, `windows32`, `linux64`, `linuxarm64`, `linuxarm`), even empty: the crate refuses an index that lacks one. Check once with `curl -I` that GitHub serves the `+` of the file names unchanged; if not, put the files on any static host under the same names.
- A private repository's release assets cannot be downloaded without a token, which `cef-dll-sys` does not send (and neither does the in-app updater, whose release address is public). Publish on a public releases-only repository or on any static host, or in a private workflow download the artifact first and point `--cef-dist` at the folder.
- Anything else with the same layout works the same way: the SDK folder is what matters.

`packaging/build.py` copies the SDK's framework into the app and puts `CEF/CODECS.txt` (what the build is and who answers for the codecs), `CEF/CREDITS.html`, `CEF/LICENSE.txt`, `THIRD_PARTY.md` and `LICENSE.txt` into every archive.

To check, build and package Sid with the new SDK, install it and open **Settings > About > Media codecs**: H.264 video and AAC audio must say Supported (with CEF's own build they say Not supported by this build), and VP9, AV1 and Opus say Supported in both. The last row says Widevine is not included. The page asks the engine through `MediaSource.isTypeSupported` and `canPlayType`, so it is the real answer; the script's own check only looks for the decoders' strings. Then play an H.264 MP4 and an AAC M4A in a tab.

## A new CEF version

The checkout is shallow and cannot move to another version, and the checks of Chromium's patches against a new version are CEF's own (`automate-git.py` stops on a patch that no longer applies). So: `build.py clean`, then build the new version with `--cef-version` **before** moving the pin, publish it, and only then change `third_party/cef/manifest.toml`, the `cef` requirement in `Cargo.toml` and the `SID_CEF_DIST` variable in one change (`docs/cef-update.md`). `packaging/cef_lag.py --codecs <index>` and the weekly `cef-lag` workflow tell when the codec-enabled build is older than the pin or two majors behind.
