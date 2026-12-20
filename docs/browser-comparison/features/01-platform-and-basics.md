# Platform and basics

[← Guide](../README.md)

9 features. ✅ Yes · 🟡 Partial · 🧩 Extension · 🖼️ UI only · — No · ❔ Unknown

| Feature | Sid | sid-browser | Chrome | Edge | Safari | Firefox | Brave | Aside |
|---|---|---|---|---|---|---|---|---|
| [Ships a macOS desktop app](#plat-macos) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Ships a Windows desktop app](#plat-windows) | ✅ | 🟡 | ✅ | ✅ | — | ✅ | ✅ | ✅ |
| [Ships a Linux desktop app](#plat-linux) | ✅ | 🟡 | ✅ | ✅ | — | ✅ | ✅ | — |
| [Ships an iOS/iPadOS app](#plat-ios) | ✅ | — | ✅ | ✅ | ✅ | ✅ | ✅ | — |
| [Ships an Android app](#plat-android) | ✅ | — | ✅ | ✅ | — | ✅ | ✅ | — |
| [Updates itself (or via OS) without manual reinstall](#plat-autoupdate) | ✅ | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Browser source (not only engine) published under an open license](#plat-opensource) | — | — | 🟡 | — | — | ✅ | ✅ | — |
| [Core browser free to use](#plat-free) | ✅ | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Interface available in Korean](#plat-korean_ui) | 🟡 | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ❔ |
| **Score** | **83** | **39** | **94** | **89** | **56** | **100** | **100** | **44** |

## Details

† marks a cell filled from background knowledge, not re-checked for this guide.

<a id="plat-macos"></a>

### Ships a macOS desktop app

`plat.macos`

- **Sid** ✅ Yes: GPUI shell + CEF native view. macOS-only code such as context menus and default browser is the most complete ([`crates/desktop/src/app.rs:105`](../../../crates/desktop/src/app.rs#L105))
- **sid-browser** ✅ Yes: Apple silicon and macOS 15+ only. The native SwiftUI+CEF app went up to 2.121.0; HEAD replaced it with a Rust shell (`apps/macos/Sources/App/App/SidBrowserApp.swift:23@ff2938f8`)
- **Chrome** ✅ Yes: Official macOS support. As of 2026-12-02, Mac Stable shows 158.0.8127.x and 159 Early Stable ([chromiumdash.appspot.com](<https://chromiumdash.appspot.com/fetch_releases?channel=Stable&platform=Mac&num=4>))
- **Edge** ✅ Yes: Universal app. macOS 13 or later required from Edge 151 ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Default macOS browser. Safari 27.x is available on macOS 27, 26 and Sequoia ([developer.apple.com](<https://developer.apple.com/documentation/safari-release-notes/safari-27-release-notes>))
- **Firefox** ✅ Yes: macOS desktop support (161.0.1 fixes macOS update failures and WebGL on older Macs) ([firefox.com](<https://www.firefox.com/en-US/firefox/161.0.1/releasenotes/>))
- **Brave** ✅ Yes: macOS desktop app. Apple Silicon and Intel ([github.com](<https://github.com/brave/brave-browser/releases/tag/v1.100.62>))
- **Aside** ✅ Yes: macOS 15.0 or later. Separate Apple Silicon and Intel builds (size about halved from v1.0.1022.1) ([docs.aside.com](<https://docs.aside.com/help/get-started.md>))

<a id="plat-windows"></a>

### Ships a Windows desktop app

`plat.windows`

- **Sid** ✅ Yes: Windows host with the CEF bootstrap sandbox (SID.exe). `packaging/build.py` writes `SID-windows-x86_64.zip` and `SHA256SUMS`, which the in-app updater accepts. Written on 2026-12-06: `engine-cef` and `desktop` (with their tests) type-check for `x86_64-pc-windows-msvc` from the Mac after the compile errors that showed up were fixed; a taskbar jump list and download progress, a tray icon, the share panel, Windows Hello, default-browser registration, an MSI and a winget manifest. Never built or run on Windows (built, not run), and some features are macOS-only ([`crates/engine-cef/src/host/windows.rs:106`](../../../crates/engine-cef/src/host/windows.rs#L106), [`packaging/build.py:53`](../../../packaging/build.py#L53), [`docs/windows-linux.md`](../../windows-linux.md), [`progress/windows-linux.md`](../progress/windows-linux.md))
- **sid-browser** 🟡 Partial: Only apps/views Windows shell code exists. No release or execution verification (`README.md:119`, `apps/views/README.md:3`)
- **Chrome** ✅ Yes: Official Windows support. 12-01 Stable 158.0.8127.107/.108 ([chromereleases.googleblog.com](<https://chromereleases.googleblog.com/2026/12/stable-channel-update-for-desktop.html>))
- **Edge** ✅ Yes: Browser preinstalled on Windows. Stable 158.0.4370.61 (12-03) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>))
- **Safari** — No: No Windows version (discontinued since 2012). Windows has only the iCloud Passwords and bookmarks extensions †
- **Firefox** ✅ Yes: Windows desktop support ([firefox.com](<https://www.firefox.com/en-US/firefox/161.0/releasenotes/>))
- **Brave** ✅ Yes: Windows desktop app (x64 and ARM64) ([github.com](<https://github.com/brave/brave-browser/releases/tag/v1.100.62>))
- **Aside** ✅ Yes: Official release on 2026-09-14. Installers for Windows 10 22H2 and 11, x64 and ARM64 ([docs.aside.com](<https://docs.aside.com/help/get-started.md>))

<a id="plat-linux"></a>

### Ships a Linux desktop app

`plat.linux`

- **Sid** ✅ Yes: Offscreen rendering presents BGRA frames in GPUI. `packaging/build.py` writes `SID-linux-x86_64.tar.gz` with the CEF runtime and `SHA256SUMS`. Written on 2026-12-06: `engine-cef` and `desktop` (with their tests) type-check for `x86_64-unknown-linux-gnu` from the Mac (a vendored `xattr` fixes GPUI's own build on Linux); a notification-area icon, launcher actions, notifications, a share prompt, Secret Service keys, default-browser registration and AppImage, deb, rpm and Flatpak recipes. Never built or run on Linux (built, not run); keyboard layouts, IME, accessibility and rendering speed are still unvalidated ([`packaging/build.py:83`](../../../packaging/build.py#L83), [`docs/windows-linux.md`](../../windows-linux.md), [`progress/windows-linux.md`](../progress/windows-linux.md))
- **sid-browser** 🟡 Partial: Only apps/views Linux shell code exists. No release or execution verification (`README.md:119`, `apps/views/README.md:3`)
- **Chrome** ✅ Yes: Linux Stable 158.0.8127.107 released ([chromereleases.googleblog.com](<https://chromereleases.googleblog.com/2026/12/stable-channel-update-for-desktop.html>))
- **Edge** ✅ Yes: deb/rpm packages provided †
- **Safari** — No: No Linux version (only other WebKitGTK-based browsers exist) †
- **Firefox** ✅ Yes: Linux support (.deb/.rpm and other packages) ([firefox.com](<https://www.firefox.com/en-US/firefox/150.0/releasenotes/>))
- **Brave** ✅ Yes: Linux packages available. Brave Origin is also free on Linux ([github.com](<https://github.com/brave/brave-browser/releases/tag/v1.100.62>))
- **Aside** — No: The download page lists only macOS and Windows ([aside.com](<https://aside.com/download>))

<a id="plat-ios"></a>

### Ships an iOS/iPadOS app

`plat.ios`

- **Sid** ✅ Yes: SwiftUI+WKWebView app for iPhone and iPad (one universal target), rewritten on 2026-12-06 on the mobile bridge v2: tabs with private tabs and snapshots, an address bar with suggestions, find, text size and desktop site per site, share, long-press menus, downloads, permission prompts, error pages, HTTPS-first, ad and tracker blocking with `WKContentRuleList`, bookmarks with folders and HTML import and export, history, reading list, Settings, a share extension, English and Korean. It builds and links for the iPhone and Simulator SDKs and its unit tests compile, but nothing was run (built, not run). Added 2026-12-11 (1.28.0 to 1.31.1): sign-up with an invite code against the hosted server, deleting the account, a sent tab as an APNs notification (the server's sender is on sid-server branch `feat/apns-sender`, not deployed), shake or pinch for Sid's summary, Ask Sid in the address bar, and `SID_CAPABILITIES` for push and the browser entitlements; the App Store path is `docs/ios-app-store.md`; Sid is listed as a browser only once Apple grants the default-browser entitlement. AI is not on mobile ([`apps/ios/SID/`](../../../apps/ios/SID/), [`crates/mobile-bridge/src/library.rs`](../../../crates/mobile-bridge/src/library.rs), [`progress/mobile-ios.md`](../progress/mobile-ios.md))
- **sid-browser** — No: No iOS target
- **Chrome** ✅ Yes: iPhone/iPad app. Gemini in Chrome on iOS also rolling out in APAC from 2026-04 (excluding Japan) ([9to5google.com](<https://9to5google.com/2026/04/20/gemini-chrome-more-countries/>))
- **Edge** ✅ Yes: iPhone/iPad app. Mobile expansion from 2026-05 including multi-tab reasoning and Journeys (US) ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/05/13/new-updates-to-edge-across-desktop-and-mobile/>))
- **Safari** ✅ Yes: Default browser on iPhone and iPad, same 27.x release cycle ([developer.apple.com](<https://developer.apple.com/documentation/safari-release-notes/safari-27-release-notes>))
- **Firefox** ✅ Yes: iOS version available. Since 2026-09 the iOS version has optional ad blocking (off by default) ([macrumors.com](<https://www.macrumors.com/2026/09/01/firefox-ios-ad-blocker/>))
- **Brave** ✅ Yes: iOS/iPadOS app (separate version numbering, 1.98.x in November) ([brave.com](<https://brave.com/latest/>))
- **Aside** — No: No iOS app. The 12/3 announcement teased a move into mobile (schedule undecided) ([unite.ai](<https://www.unite.ai/aside-raises-6-million-ai-browser-agent/>))

<a id="plat-android"></a>

### Ships an Android app

`plat.android`

- **Sid** ✅ Yes: Compose+WebView app (minSdk 26): tabs, address bar, back/forward, session restore, bookmarks, and visit history with remove and clear, from the same Rust library. AI is not on mobile yet. The Kotlin code was not compiled here, because no JDK or Android SDK is installed ([`apps/android/app/src/main/java/org/sid/browser/LibrarySheet.kt`](../../../apps/android/app/src/main/java/org/sid/browser/LibrarySheet.kt), [`crates/mobile-bridge/src/library.rs`](../../../crates/mobile-bridge/src/library.rs))
- **sid-browser** — No: No Android target
- **Chrome** ✅ Yes: Android app. In 2026, Gemini in Chrome and auto browse expanded to Android ([developer.chrome.com](<https://developer.chrome.com/blog/chrome-at-io26>))
- **Edge** ✅ Yes: Android app (partial extension support, Copilot features) ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/05/13/new-updates-to-edge-across-desktop-and-mobile/>))
- **Safari** — No: No Android app †
- **Firefox** ✅ Yes: Android version available (supports extensions), extending to Google built-in for cars ([firefox.com](<https://www.firefox.com/en-US/blog/firefox-161-updates/>))
- **Brave** ✅ Yes: Android app (same 1.100.x line as desktop) ([brave.com](<https://brave.com/latest/>))
- **Aside** — No: No Android app. Mobile is at the planning stage (schedule undecided) ([unite.ai](<https://www.unite.ai/aside-raises-6-million-ai-browser-agent/>))

<a id="plat-autoupdate"></a>

### Updates itself (or via OS) without manual reinstall

`plat.autoupdate`

- **Sid** ✅ Yes (1.153.0, compiled and unit-tested, not run in the app): Sid looks for a newer release on `helpmesid.com/downloads/` every five hours (on by default, through the profile's proxy), downloads and checks it in the background and replaces the installed copy when Sid quits, without a question and without starting Sid again; Settings > About > Check does the same by hand and restarts. The archive is checked against `SHA256SUMS`; the copy it replaced is kept beside the new one, and About offers Go back to it (the Windows helper keeps the copy the same way). Only packaged builds made with the release key update themselves. A build made with `SID_UPDATE_PUBLIC_KEY` also refuses an update whose `SHA256SUMS.sig`, an Ed25519 signature made by `packaging/sign_release.py`, that key did not make, and About says when a build checks no signatures. Since 2026-12-11 the release key exists and 1.27.2, the first public release, is at `sid0709/sid-releases`: signed with a Developer ID, notarized, its `SHA256SUMS` signed (`docs/release.md`, `docs/release-runner.md`). The check and the download go through the profile's route (not while its relay is down) and follow redirects (tested against a local redirect). Not run: the install against a published release, the signature check, the background check and Go back (2026-12-04 and 2026-12-06, compiled, not run) ([`crates/desktop/src/update.rs`](../../../crates/desktop/src/update.rs), [`crates/desktop/src/update/signature.rs`](../../../crates/desktop/src/update/signature.rs), [`crates/desktop/src/update/rollback.rs`](../../../crates/desktop/src/update/rollback.rs), [`crates/desktop/src/app/updates.rs`](../../../crates/desktop/src/app/updates.rs))
- **sid-browser** 🟡 Partial: `sid update` CLI replaces the app after checking SHA-256, signature and bundle id. The in-app check is disabled because the service URL is empty (`crates/cli/src/update.rs:5`, `apps/macos/Config/Info.plist:100@ff2938f8`)
- **Chrome** ✅ Yes: Background auto-update. 2-week release cycle since Chrome 153 (2026-09-08) ([developer.chrome.com](<https://developer.chrome.com/blog/chrome-two-week-start>))
- **Edge** ✅ Yes: Auto-update, 2-week cycle from 2026-08 (152). For business use, restarts to update when idle ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Updated through macOS Software Update. Safari 27.x is also provided for earlier macOS versions ([developer.apple.com](<https://developer.apple.com/documentation/safari-release-notes/safari-27_2-release-notes.md>))
- **Firefox** ✅ Yes: Own automatic updates †
- **Brave** ✅ Yes: Auto-updates through the built-in updater; check at brave://settings/help †
- **Aside** ✅ Yes: The browser updates itself (self-update in 2026-03). CLI uses aside --update ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="plat-opensource"></a>

### Browser source (not only engine) published under an open license

`plat.opensource`

- **Sid** — No: Not published. The `LICENSE` is a temporary proprietary text (the owner chose it on 2026-12-06 and does not plan to share the source; the holder name is a placeholder), `Cargo.toml` still says MIT OR Apache-2.0 with `publish = false`, and `THIRD_PARTY.md` (771 crates, CEF, Chromium and FFmpeg notices) goes into every archive. Whether to publish the source, and under what, is the owner's decision ([`LICENSE`](../../../LICENSE), [`THIRD_PARTY.md`](../../../THIRD_PARTY.md), [`progress/release.md`](../progress/release.md))
- **sid-browser** — No: LICENSE is proprietary. Source is not open (`LICENSE:1`)
- **Chrome** 🟡 Partial: Google Chrome builds are closed source. The underlying Chromium browser is open source under BSD-style licenses †
- **Edge** — No: The Edge browser is proprietary. Only the underlying Chromium is open source †
- **Safari** — No: The Safari app is closed source. Only the WebKit engine is open †
- **Firefox** ✅ Yes: Full browser source is open (MPL 2.0) †
- **Brave** ✅ Yes: brave-core published on GitHub under MPL 2.0 †
- **Aside** — No: Browser source is closed. Only benchmark repositories and the like are public on GitHub ([browseros.com](<https://www.browseros.com/compare/browseros-neo-vs-aside/>))

<a id="plat-free"></a>

### Core browser free to use

`plat.free`

- **Sid** ✅ Yes: No paid tier or account. Using AI incurs costs on your own API key ([`crates/desktop/src/sidebar/key_card.rs:57`](../../../crates/desktop/src/sidebar/key_card.rs#L57))
- **sid-browser** 🟡 Partial: No payment or locking in code. The license sets terms of use, and AI costs are on your own model key (`LICENSE:22`)
- **Chrome** ✅ Yes: The browser itself is free. Only some AI features, such as auto browse, require a paid Google AI subscription ([support.google.com](<https://support.google.com/chrome/answer/16821166>))
- **Edge** ✅ Yes: The browser itself is free. Some Copilot agent features require a Microsoft 365 subscription ([blogs.windows.com](<https://blogs.windows.com/msedgedev/2026/05/13/new-updates-to-edge-across-desktop-and-mobile/>))
- **Safari** ✅ Yes: Included with the OS. Some privacy features (Private Relay etc.) require iCloud+ ([support.apple.com](<https://support.apple.com/en-us/102602>))
- **Firefox** ✅ Yes: Free †
- **Brave** ✅ Yes: Base browser is free. Origin, Leo Premium, VPN, etc. are optional paid items ([brave.com](<https://brave.com/blog/brave-origin/>))
- **Aside** ✅ Yes: Free plan $0: includes agent, Vault and memory, 500 credits per month. Account required ([aside.com](<https://aside.com/pricing>))

<a id="plat-korean_ui"></a>

### Interface available in Korean

`plat.korean_ui`

- **Sid** 🟡 Partial: Menus, context menus, the bars, download questions, the Settings pages (every Settings text goes through typed helpers and tests fail when a word has no Korean), the history, bookmarks and downloads pages, the Sid panel and the start page show Korean when Sid's language is Korean (Settings > Languages, or a Korean system), about 1,450 entries. Still English: the engine's feed-problem texts, some sentences built with `format!`, a few window prompts and tooltips (the owner's agent is finishing that pass, WP16); built-in skills and stored defaults stay English on purpose. How Korean fits and wraps in the layouts was never seen (2026-12-06, built, not run) ([`crates/desktop/src/locale/ko.rs`](../../../crates/desktop/src/locale/ko.rs), [`crates/desktop/src/locale/coverage.rs`](../../../crates/desktop/src/locale/coverage.rs), [`progress/small-gaps.md`](../progress/small-gaps.md))
- **sid-browser** 🟡 Partial: App strings in ko.lproj are only 153 machine-translated lines (key menus missing). Shared settings pages are fully in ko (`apps/macos/Sources/App/App/AppLanguages.swift:8@ff2938f8`)
- **Chrome** ✅ Yes: Korean UI supported. Gemini in Chrome's supported languages also include Korean ([support.google.com](<https://support.google.com/chrome/answer/17140089>))
- **Edge** ✅ Yes: Korean UI supported †
- **Safari** ✅ Yes: Korean UI, following the macOS language †
- **Firefox** ✅ Yes: Korean (ko) build and language pack †
- **Brave** ✅ Yes: Chromium-based multilingual UI includes Korean †
- **Aside** ❔ Unknown: The founding team is Korean, but no list of supported UI languages is in public materials (docs and menu names are in English) †
