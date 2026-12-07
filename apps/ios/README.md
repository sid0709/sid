# Sid for iPhone and iPad

A browser for iOS and iPadOS written in SwiftUI. Pages are drawn by `WKWebView`. Tabs, bookmarks, history, the reading list, settings, ad and tracker blocking, HTTPS-first and the download list live in the same Rust core as Sid for desktop (`crates/mobile-bridge`, reached through UniFFI). The Android app (`apps/android`) is built on the same bridge and has the same screens and words.

Bundle id `org.sid.browser` (the share extension is `org.sid.browser.share`), iOS and iPadOS 17.0 or later, one universal target. English and Korean.

**Status.** Nothing in `apps/ios` has been run. It compiles and links with Xcode 27.2 for the iPhone SDK and for the Simulator SDK (`xcodebuild build`, no signing). No simulator was booted and no device was used while writing it, so treat the manual list in `docs/browser-comparison/progress/mobile-ios.md` as the first real test.

## Prerequisites

- A Mac with Xcode 16 or later (the project uses synchronized folders, which Xcode 16 introduced; it was written and compiled with Xcode 27.2).
- Rust (`rustup`) with the iOS targets: `rustup target add aarch64-apple-ios aarch64-apple-ios-sim` (add `x86_64-apple-ios` on an Intel Mac). The Simulator target must match the Mac: Apple Silicon uses `aarch64-apple-ios-sim`.
- Nothing else: no CocoaPods, no Swift packages.

## Build and run

```sh
apps/ios/prepare.sh simulator     # or: apps/ios/prepare.sh device
open apps/ios/SID.xcodeproj       # scheme SID, pick an iPhone or iPad simulator, Run
```

`prepare.sh` builds `mobile-bridge` for this Mac to generate the Swift bindings (`apps/ios/Generated/sid_mobile.swift` and the C header and module map), then cross-compiles `libsid_mobile.a` for the chosen SDK into `apps/ios/Generated/iphonesimulator/<arch>/` or `apps/ios/Generated/iphoneos/arm64/`. `Generated/` is git-ignored: run the script again after a fresh clone, after `cargo clean` and after any change to `crates/mobile-bridge`. The error `library 'sid_mobile' not found` means the library for the SDK you are building for is missing; the Swift errors `has no member` or `extra argument` mean the bindings are older than the Rust code.

Compile without Xcode's window (and without signing), as a check:

```sh
cd apps/ios
xcodebuild -project SID.xcodeproj -scheme SID -sdk iphonesimulator -configuration Debug \
  -destination 'generic/platform=iOS Simulator' CODE_SIGNING_ALLOWED=NO build
xcodebuild -project SID.xcodeproj -scheme SID -sdk iphoneos -configuration Debug \
  -destination 'generic/platform=iOS' CODE_SIGNING_ALLOWED=NO build
```

The Simulator builds need the Simulator library and the device builds need the device one; run `prepare.sh` for each SDK you use.

## Signing and your own bundle id

Everything builds and runs in the Simulator unsigned. A device needs a signing team, set on **both** targets (`SID` and `SIDShare`, Signing & Capabilities), or once for both in a git-ignored file `apps/ios/Local.xcconfig` next to `Build.xcconfig`:

```
DEVELOPMENT_TEAM = ABCDE12345
SID_BUNDLE_ID = com.example.sid
```

`SID_BUNDLE_ID` is the app's bundle id (the share extension adds `.share`). Change it when `org.sid.browser` is not yours to register.

For a release from CI, pass the same two settings on the command line, so that no secret is stored in the repository:

```sh
xcodebuild archive -project apps/ios/SID.xcodeproj -scheme SID -configuration Release \
  -destination 'generic/platform=iOS' -archivePath build/SID.xcarchive \
  DEVELOPMENT_TEAM="$SID_IOS_TEAM" SID_BUNDLE_ID="$SID_IOS_BUNDLE_ID" -allowProvisioningUpdates \
  -authenticationKeyPath "$ASC_KEY_PATH" -authenticationKeyID "$ASC_KEY_ID" -authenticationKeyIssuerID "$ASC_ISSUER_ID"
```

Without a team the same command with `CODE_SIGNING_ALLOWED=NO` still compiles, which is what the unsigned builds do. Set the version in `Common.xcconfig` (`MARKETING_VERSION`, `CURRENT_PROJECT_VERSION`); there is no app icon yet.

## Default browser

iOS lets a person pick a default browser (Settings > Apps > Default Apps > Browser App), but only for apps that carry Apple's `com.apple.developer.web-browser` entitlement, which Apple grants to a developer team on request. The app already declares the `http` and `https` URL schemes and opens any web link it is handed (`BrowserStore.handleIncoming`); the entitlement is the one thing missing. When Apple approves your team:

1. Make sure the app's bundle id is yours (`SID_BUNDLE_ID`) and that the approved entitlement is on its provisioning profile.
2. In `apps/ios/Build.xcconfig` remove the `//` before `CODE_SIGN_ENTITLEMENTS = Signing/Browser.entitlements`. The file is not used before that, because a signed build with an entitlement the team does not have fails.

Until then, "Open in Sid" in the share sheet (below) and `sid://` links are the way other apps hand pages to Sid. Settings > Default browser says the same in the app's words.

## Open in Sid (share extension)

`ShareExtension/` is an app extension that shows "Open in Sid" in the share sheet of Safari and other apps. It takes the shared page (or the shared text), builds `sid://open?url=...` (or `sid://search?q=...`) and asks the system to open it; the app checks the address and opens it in a tab. The extension cannot call `UIApplication` directly, so it finds it up the responder chain and calls `open(_:options:completionHandler:)` by selector (the usual way; unverified on the newest iOS releases, see the manual list).

Other links the app opens: `sid://new-tab`, `sid://new-private-tab`, web links, and HTML files (a bookmarks export from another browser: the app asks before adding what is in it).

## What is in the folders

| Path | What |
|---|---|
| `SID/Store` | `BrowserStore`: the state holder. It owns the bridge objects (`MobileBrowser`, `MobileLibrary`, `MobileShields`, `MobileHttps`, `MobileDownloads`, `MobileSync`), one `PageController` per tab, and turns what the web views report into published state. Tab order, selection and the session stay in Rust. |
| `SID/Web` | `PageController` (one tab's `WKWebView` with its navigation, UI and gesture delegates), `PageHost`, error pages and the long-press hit test |
| `SID/Services` | the blocker's list updater, downloads (`WKDownload`), the network monitor |
| `SID/UI/Browser`, `Tabs` | the browser screen, address bar, suggestions, menus, find bar, tab switcher, new tab page, prompts |
| `SID/UI/Library`, `Settings` | bookmarks, history, reading list, downloads, Settings, and the sync screens (hidden while `syncEnabled()` is false) |
| `SID/Resources`, `SID/Assets.xcassets` | `en.lproj` and `ko.lproj`: `Localizable.strings`, `.stringsdict` (plurals) and `InfoPlist.strings` (generated, see below); the app icon (a placeholder) |
| `ShareExtension` | the "Open in Sid" extension |
| `SIDTests` | unit tests, hosted by the app (see Tests) |
| `Generated` | UniFFI output and the Rust libraries (git-ignored) |
| `tools` | `sync_strings.py` and the iOS-only strings |
| `Signing` | the default-browser entitlement, ready to switch on |
| `Common.xcconfig`, `Build.xcconfig`, `Share.xcconfig` | build settings (shared, app, extension) |

`SID.xcodeproj` uses synchronized folders for `SID/` and `ShareExtension/`: a new Swift file or resource in those folders is part of the target without editing the project.

## Tests

```sh
xcrun simctl list devices available            # pick an iPhone simulator
xcodebuild test -project apps/ios/SID.xcodeproj -scheme SID -destination 'platform=iOS Simulator,name=<a device from the list>' CODE_SIGNING_ALLOWED=NO
```

or Product > Test (Cmd-U) in Xcode. `SIDTests` is hosted by the app, so the app starts in the Simulator while they run. They cover the order of address-bar suggestions (the Android cases), the load-error mapping, the long-press hit test, both word tables with their plurals (every key in both languages, same placeholders, Korean really Korean), and a smoke test of the generated bindings and the Rust library (tabs and private tabs, address rules, bookmarks and history across a restart, HTTPS-first, error page escaping, download names, the blocker, and the signed-out sync entry points). `xcodebuild build-for-testing` compiles them; they have not been run. The rules behind the bridge are tested in Rust: `cargo test -p mobile-bridge`.

## Words

Both apps use the same keys (the Android resource names, such as `address_hint`) and the same English and Korean wording. The iOS tables are generated:

```sh
python3 apps/ios/tools/sync_strings.py
```

It reads `apps/android/app/src/main/res/values` and `values-ko` plus the iOS-only strings in `apps/ios/tools/strings/*.json`, and writes `SID/Resources/{en,ko}.lproj`. It stops with `PROBLEM` lines if a key is missing in one language or a placeholder differs. In code, use `t("key")`, `t("key", args...)` and `tplural("key", args..., count)` (`SID/L10n.swift`), never a literal. To test Korean, set the Simulator's language to Korean, or add `-AppleLanguages (ko)` to the scheme's arguments.

## Blocking

WebKit blocks only with rules compiled ahead. At start the app compiles the content-blocker JSON that the bridge made from the filter lists (the same four lists as desktop), downloads the lists once a day (`MobileShields.listsToFetch`), has the bridge turn them into two rule files and compiles those with `WKContentRuleListStore`. The rules are put on each tab's web view except for sites where blocking was turned off (page menu). The first run downloads the lists, so ads are blocked a minute or two after the first start. Settings > Ads and trackers shows the state and has "Update lists now". WebKit does not say how many requests it blocked, so there is no counter.

## Sync

Open **Settings > Sid Account** in a regular tab and enter the HTTPS address of your Sid server. You can register, sign in, recover the account with its recovery key, and sign out. Save the recovery key when registration shows it. The account key and tokens are stored in the device's Keychain.

Open tabs, bookmarks, visit history and the reading list each have an opt-in switch. Other devices' tabs appear in the page menu. **Send to device** is available from that menu, the share sheet, and a link's long-press menu. Received tabs are listed under Sid Account. Opening or dismissing one acknowledges it. Local notifications require the separate switch and iOS permission.

While a regular tab is in front, a server-sent event prompts a refresh. The app also polls every 30 seconds and asks iOS for periodic background refreshes. iOS chooses when those background jobs run. The foreground stream stops in private mode and when the app goes to the background. APNs wake-ups require server and release configuration and are not part of this build. Mobile sync covers the four collections above.

## Known limits

- Find in page uses `WKWebView.find`, which says only whether there is a match, so there is no "3 of 12" count.
- Geolocation: WebKit asks for it itself and keeps its own choice, so Settings > Site permissions lists only camera and microphone decisions made in Sid.
- Text size uses the page zoom (`pageZoom`), the same meaning as desktop's zoom.
- Private tabs share one non-persistent website data store; it is dropped when the last private tab closes. Files downloaded in a private tab are kept and listed, as on Android.
- Not done: Home Screen quick actions, Handoff and Spotlight for the current page, a privacy manifest (`PrivacyInfo.xcprivacy`, needed for the App Store), reordering tabs by dragging (the card menu has "Move to start").
