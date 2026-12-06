# Performance and media

[← Guide](../README.md)

6 features. ✅ Yes · 🟡 Partial · 🧩 Extension · 🖼️ UI only · — No · ❔ Unknown

| Feature | Sid | sid-browser | Chrome | Edge | Safari | Firefox | Brave | Aside |
|---|---|---|---|---|---|---|---|---|
| [Energy / battery saver](#perf-energy) | 🟡 | ✅ | ✅ | ✅ | 🟡 | — | ✅ | ❔ |
| [Preload / prefetch setting](#perf-preload) | ✅ | ✅ | ✅ | ✅ | ✅ | ❔ | ❔ | ❔ |
| [Per-tab/process resource view](#perf-task_manager) | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ |
| [Toggle hardware acceleration](#perf-gpu_toggle) | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ✅ |
| [User-set RAM/CPU/network limits](#perf-limits) | 🟡 | — | — | 🟡 | — | — | — | ❔ |
| [Plays H.264/AAC and DRM (Widevine/FairPlay) video](#perf-proprietary_codecs) | 🟡 | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **Score** | **58** | **75** | **83** | **92** | **42** | **50** | **67** | **50** |

## Details

† marks a cell filled from background knowledge, not re-checked for this guide.

<a id="perf-energy"></a>

### Energy / battery saver

`perf.energy`

- **Sid** 🟡 Partial: Changes the Chromium battery saver setting value (20% or below/unplugged/always). Actual effect in CEF unverified ([`crates/engine-cef/src/runtime/energy.rs:10`](../../../crates/engine-cef/src/runtime/energy.rs#L10))
- **sid-browser** ✅ Yes: Performance > Energy Saver: at 20% battery or below / when unplugged (Chromium BatterySaver) (`apps/macos/Sources/Chromium/ChromiumBrowserView.mm:2659@ff2938f8`)
- **Chrome** ✅ Yes: Settings > Performance > Energy Saver: when on battery or when the level is low †
- **Edge** ✅ Yes: Energy saver mode ('Efficiency mode' renamed in 144), PC gaming boost ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** 🟡 Partial: No dedicated power saving mode. WebKit power efficiency (improved in 27) + macOS Low Power Mode ([9to5mac.com](<https://9to5mac.com/2026/06/09/heres-everything-new-coming-to-safari-on-macos-27-golden-gate/>))
- **Firefox** — No: No dedicated power saving mode (relies on tab unload and OS low power mode) †
- **Brave** ✅ Yes: Energy Saver (laptops) †
- **Aside** ❔ Unknown: Has Memory Saver, but no mention of an energy/battery saver mode †

<a id="perf-preload"></a>

### Preload / prefetch setting

`perf.preload`

- **Sid** ✅ Yes: Settings > Performance: page preloading (standard/extended). Always off for proxy profiles ([`crates/engine-cef/src/runtime/preferences.rs:170`](../../../crates/engine-cef/src/runtime/preferences.rs#L170))
- **sid-browser** ✅ Yes: Preload pages: Standard/Extended/off, per profile. Always off for proxy profiles (`apps/macos/Sources/App/Browser/Library.swift:1123@ff2938f8`)
- **Chrome** ✅ Yes: Settings > Performance > Preload pages (Standard/Extended/off) †
- **Edge** ✅ Yes: Page preloading setting †
- **Safari** ✅ Yes: Settings > Search > Preload Top Hit in the background ([support.apple.com](<https://support.apple.com/guide/safari/sfria1042d31/mac>))
- **Firefox** ❔ Unknown: Could not confirm whether a preload toggle exists on the settings screen †
- **Brave** ❔ Unknown: Whether a preload setting is provided is not confirmed †
- **Aside** ❔ Unknown: Has new tab preloading, but no mention of a user preload setting ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="perf-task_manager"></a>

### Per-tab/process resource view

`perf.task_manager`

- **Sid** ✅ Yes: Tab bar menu Task Manager: per-tab CPU and MB, End ([`crates/desktop/src/chrome/popup/task_manager.rs:11`](../../../crates/desktop/src/chrome/popup/task_manager.rs#L11)). Also a page, `sid://tasks`, that reads CEF's task manager about once a second while shown and lists processes by memory with CPU and an End process button (not in private windows; 2026-12-06, built, not run) ([`crates/desktop/src/window/tasks.rs`](../../../crates/desktop/src/window/tasks.rs), [`progress/G1.md`](../progress/G1.md))
- **sid-browser** ✅ Yes: ⇧Esc Task Manager window (`apps/macos/Sources/App/App/SidBrowserApp.swift:358@ff2938f8`)
- **Chrome** ✅ Yes: Chrome Task Manager: memory and CPU per tab and extension, end process †
- **Edge** ✅ Yes: Browser task manager (resources per tab and extension) †
- **Safari** — No: No built-in task manager. Check per-tab processes in Activity Monitor †
- **Firefox** ✅ Yes: about:processes (Task Manager): CPU and memory per tab and process †
- **Brave** ✅ Yes: Brave task manager (Shift+Esc) †
- **Aside** ✅ Yes: Presumed inherited from the Chromium task manager †

<a id="perf-gpu_toggle"></a>

### Toggle hardware acceleration

`perf.gpu_toggle`

- **Sid** ✅ Yes: Hardware acceleration toggle in Settings > System ([`crates/engine-cef/src/runtime/startup.rs:257`](../../../crates/engine-cef/src/runtime/startup.rs#L257))
- **sid-browser** ✅ Yes: Turn off graphics acceleration in Settings > System (--disable-gpu) (`apps/macos/Sources/Chromium/ChromiumEngine.mm:353@ff2938f8`)
- **Chrome** ✅ Yes: Settings > System > Use graphics acceleration when available †
- **Edge** ✅ Yes: Settings > System > use graphics acceleration †
- **Safari** — No: No setting to turn off hardware acceleration †
- **Firefox** ✅ Yes: Turn off hardware acceleration in Performance settings †
- **Brave** ✅ Yes: Hardware acceleration toggle †
- **Aside** ✅ Yes: Presumed inherited from the Chromium hardware acceleration setting †

<a id="perf-limits"></a>

### User-set RAM/CPU/network limits

`perf.limits`

- **Sid** 🟡 Partial: Built, not run: Settings > Performance > Resource limits sets a network speed (Off, 3G, Slow 4G, Fast 4G, or a custom speed and delay; there is no Offline choice, so a forgotten limit cannot cut the profile off), a processor slowdown (2x, 4x, 6x or 20x) through DevTools' network and CPU emulation on every page of the profile, private windows included, sleeping of inactive tabs after 5, 15, 30 or 60 minutes, and, behind a warning and a restart, a cap on script memory (512 MB to 4 GB, one value for the whole app). Whether the throttling holds after cross-site navigations and in popups needs a run, and cross-process iframes are not slowed (2026-12-06) ([`crates/browser-core/src/preferences/limits.rs`](../../../crates/browser-core/src/preferences/limits.rs), [`crates/engine-cef/src/automation/limits.rs`](../../../crates/engine-cef/src/automation/limits.rs), [`progress/G1.md`](../progress/G1.md))
- **sid-browser** — No: No CPU, memory or network limit settings
- **Chrome** — No: No setting for RAM, CPU, or network limits †
- **Edge** 🟡 Partial: RAM resource controls (policy added in 143, with platform limitations) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** — No: No RAM, CPU or network limit settings †
- **Firefox** — No: No RAM, CPU or network limit settings †
- **Brave** — No: No RAM or CPU limit settings †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="perf-proprietary_codecs"></a>

### Plays H.264/AAC and DRM (Widevine/FairPlay) video

`perf.proprietary_codecs`

- **Sid** 🟡 Partial: Built, not run, and no codec build exists yet: today's Sid uses CEF's standard minimal distribution and plays neither H.264/AAC nor DRM. Written on 2026-12-06 for the owner to run at the very end: `packaging/cef-build/build.py` (checks the machine, fetches CEF's sources, builds CEF 158 with `proprietary_codecs=true ffmpeg_branding=Chrome` in resumable, memory-aware stages, estimated at 12 to 20 hours, and installs the result in the layout `download-cef` makes), a manual CI workflow, `packaging/build.py --cef-dist` to bundle the result with its notices and a `CODECS.txt`, and `docs/cef-codecs.md`. Settings > About > Media codecs shows what a build supports. DRM (Widevine) stays out by decision; the licence questions (AVC and AAC pools, FFmpeg under the LGPL) are the owner's ([`packaging/cef-build/build.py`](../../../packaging/cef-build/build.py), [`docs/cef-codecs.md`](../../cef-codecs.md), [`progress/release.md`](../progress/release.md))
- **sid-browser** 🟡 Partial: H.264/AAC included in the own engine build. Widevine DRM playback (Netflix etc.) unverified (`engine/build.sh:417`)
- **Chrome** ✅ Yes: H.264/AAC and Widevine DRM playback †
- **Edge** ✅ Yes: H.264/AAC and DRM playback †
- **Safari** ✅ Yes: H.264, HEVC, AAC, FairPlay DRM playback (no Widevine) †
- **Firefox** ✅ Yes: H.264/AAC, Widevine DRM; MKV playback (FLAC, MP3, PCM) from 160 ([firefox.com](<https://www.firefox.com/en-US/firefox/160.0/releasenotes/>))
- **Brave** ✅ Yes: H.264/AAC playback; Widevine is used after consenting to installation †
- **Aside** ✅ Yes: Streaming/DRM playback: update the Widevine module at aside://components ([docs.aside.com](<https://docs.aside.com/help/troubleshooting.md>))
