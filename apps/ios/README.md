# Sid for iPhone and iPad

A browser for iOS and iPadOS written in SwiftUI. Pages are drawn by `WKWebView`. Tabs, bookmarks, history, the reading list, settings, ad and tracker blocking, HTTPS-first and the download list live in the same Rust core as Sid for desktop (`crates/mobile-bridge`, reached through UniFFI). The Android app (`apps/android`) is built on the same bridge and has the same screens and words.

Bundle id `org.sid.browser` (the share extension is `org.sid.browser.share`, the widgets `org.sid.browser.widgets`), iOS and iPadOS 17.0 or later, one universal target. English and Korean.

**Status.** Nothing in `apps/ios` has been run. It compiles and links with Xcode 27.2 for the iPhone SDK and for the Simulator SDK (`xcodebuild build`, no signing). No simulator was booted and no device was used while writing it, so the first run is the first real test. (The list of manual checks was taken out of `docs/` on 2026-12-21; the git history of `docs/browser-comparison/progress/mobile-ios.md` has it.)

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

Everything builds and runs in the Simulator unsigned. A device build signs with the team and bundle id in `Common.xcconfig`, Sid's own: the paid team `MKYG9C684S` and `org.sid.browser`. The project file pins no team, so that one setting signs every target (`SID`, `SIDShare`, `SIDWidgets` and the tests). To sign with another team, for example a free personal team, set it with a bundle id of its own in a git-ignored file `apps/ios/Local.xcconfig` next to `Build.xcconfig`:

```
DEVELOPMENT_TEAM = ABCDE12345
SID_BUNDLE_ID = com.example.sid
```

`SID_BUNDLE_ID` is the app's bundle id (the share extension adds `.share`, the widgets `.widgets`). A bundle id belongs to one team only, so another team needs its own: a free team that builds `org.sid.browser` keeps it from Sid's team (`docs/ios-app-store.md`, section 1). Set the team in these files, not in Xcode's Signing & Capabilities tab: Xcode writes a team picked there into the project file, where it wins over both files.

`SID_CAPABILITIES`, set in the same file, says what the team may sign, and the app reads it back (`SidCapabilities`), so it never offers what its signature lacks:

- `none` (the default): no entitlements, for a free personal team;
- `push`: `Signing/Push.entitlements`, for a paid team: a tab sent from another device arrives as a notification (see Sync);
- `browser`: `Signing/Browser.entitlements`, once Apple has granted the team the default-browser entitlement: push too, Sid can be the default browser, and passkeys work.

`Build.xcconfig` picks the entitlements file by it; a build that asks for an entitlement the team or its profile lacks fails to sign. The steps from here to the App Store (the team and bundle id, the APNs key, Apple's entitlement request, the App Store Connect record, the privacy answers, icons and screenshots) are in `docs/ios-app-store.md`.

For a release build, pass the same two settings on the command line, so that no secret is stored in the repository:

```sh
xcodebuild archive -project apps/ios/SID.xcodeproj -scheme SID -configuration Release \
  -destination 'generic/platform=iOS' -archivePath build/SID.xcarchive \
  DEVELOPMENT_TEAM="$SID_IOS_TEAM" SID_BUNDLE_ID="$SID_IOS_BUNDLE_ID" -allowProvisioningUpdates \
  -authenticationKeyPath "$ASC_KEY_PATH" -authenticationKeyID "$ASC_KEY_ID" -authenticationKeyIssuerID "$ASC_ISSUER_ID"
```

Without a team the same command with `CODE_SIGNING_ALLOWED=NO` still compiles, which is what the unsigned builds do. Set the version in `Common.xcconfig` (`MARKETING_VERSION`, `CURRENT_PROJECT_VERSION`); the app icon is still a placeholder.

`tools/archive.sh` does the whole release build: it builds the device library, archives with the team, bundle id and account server of `Common.xcconfig` (never those of `Local.xcconfig`; `SID_IOS_TEAM`, `SID_IOS_BUNDLE_ID` and `SID_IOS_SERVER_URL` set others) and `SID_IOS_CAPABILITIES` (push by default), and exports `target/ios/<version>-<build>/SID.ipa` with `Signing/ExportOptions.plist` (App Store Connect, automatic signing). It uploads nothing unless it is given `--upload`.

## Default browser

iOS lets a person pick a default browser (Settings > Apps > Default Apps > Browser App), but only for apps that carry Apple's `com.apple.developer.web-browser` entitlement, which Apple grants to a developer team on request (the form and how Sid meets Apple's criteria: `docs/ios-app-store.md`, section 4). The app already declares the `http` and `https` URL schemes and opens any web link it is handed (`BrowserStore.handleIncoming`); the entitlement is the one thing missing. When Apple approves your team:

1. Make sure the app's bundle id is yours (`SID_BUNDLE_ID`) and that the approved entitlement is on its provisioning profile.
2. Set `SID_CAPABILITIES = browser` in `Local.xcconfig`. Before that `Signing/Browser.entitlements` is not used, because a signed build with an entitlement the team does not have fails.

Settings > Default browser says "Sid is your default browser" when iOS 18.2 or later says so (`UIApplication.isDefault`).

The same entitlement brings passkeys: Apple's separate passkey entitlement is for macOS browsers, and on iOS WKWebView answers WebAuthn (passkeys and security keys) for any site once the app has this one. Sid adds nothing in the way. In a build without it, WebKit refuses every passkey request, so a page-world script (`UI/Vault/PasskeyNotice.swift`, only in such builds) reports a page's request (not the passkey autofill a page asks for on load) and Sid says why it cannot answer; Settings > Passwords and autofill has a Passkeys row that says which.

Until then, "Open in Sid" in the share sheet (below) and `sid://` links are the way other apps hand pages to Sid. Settings > Default browser says the same in the app's words.

## Open in Sid (share extension)

`ShareExtension/` is an app extension that shows "Open in Sid" in the share sheet of Safari and other apps. It takes the shared page (or the shared text), builds `sid://open?url=...` (or `sid://search?q=...`) and asks the system to open it; the app checks the address and opens it in a tab. The extension cannot call `UIApplication` directly, so it finds it up the responder chain and calls `open(_:options:completionHandler:)` by selector (the usual way; unverified on the newest iOS releases, see the manual list).

Other links the app opens: `sid://new-tab`, `sid://new-private-tab`, web links, and HTML files (a bookmarks export from another browser: the app asks before adding what is in it).

## Widgets

`Widgets/` is a WidgetKit extension (`SIDWidgets`, its settings in `Widgets.xcconfig`, its words the `ios_widget_` strings of `tools/strings/ios_widgets.json`, written into `Widgets/Resources` by `sync_strings.py`).

- **Search**: on the Home Screen a small square (the Sid mark and a search pill) or a medium one (the search pill and four buttons: new tab, private tab, scan a code, voice search); on the Lock Screen a search pill, a round search button or a line over the clock.
- **Quick action**: one thing chosen with Edit Widget (search, new tab, new private tab, scan a code, voice search), small on the Home Screen, round or a line on the Lock Screen.

Every tap opens a `sid://` link that the app already carries out (`sid://new-tab`, `sid://new-private-tab`, `sid://scan`, `sid://voice`); an empty `sid://search?q=` opens the start page (or a new regular tab) with the address field ready for typing. The widgets read nothing of the app's, so there is no App Group and nothing to keep up to date.

## Watching pages for changes

`UI/PageWatch` is Safari's Notify Me without AI. The page menu offers "Watch this page for changes" and, for text selected on the page first, "Watch the selected text for changes"; a watched page offers "Stop watching this page". Never in a private tab.

- **What is compared.** The page is read with one request, as a browser asks for it but without its scripts, cookies or cache (an ephemeral `URLSession`, through Sid's proxy when one is set, with the browser's own user agent). Its readable text (no head, scripts, styles, comments or SVG; character references decoded) is taken with every space removed, so a new layout or new line breaks is no change, and its SHA-256 is kept (`PageWatchText.swift`). For a part, the selected words are found in that text, with up to 32 characters before and after them as anchors; a check compares what stands between the anchors now.
- **Setting up.** The page is read twice a second apart: a page (or part) that differs each time it loads is refused with a word on why, and words that the site draws by script (not in its HTML) are refused too.
- **When it checks.** When the app comes forward (pages last read over 30 minutes ago) and in a `BGAppRefreshTask` (`<bundle id>.page-watch`, asked for an hour ahead). iOS decides when, and whether, background refreshes run; Settings says so in those words. Four pages are read at a time, the longest waiting first.
- **Changes.** A changed page gets a notification (asked for the first time a page is watched); a tap opens it in a regular tab. Only these notifications show while Sid is in front (`WatchNotifications`, the app's notification delegate). Settings > Watched pages lists every watch with its state (changed, last checked, stopped); a tap opens the page, Stop ends the watch.
- **Ending.** A watch with no change for 30 days stops by itself and stays listed, with Remove, until the person takes it away. The list is `page-watch.json` next to the library.

## Web extensions

`UI/Extensions` loads web extensions with WebKit's `WKWebExtension` API, on iOS 18.4 and later (below that, Settings says they need a newer iOS and nothing else changes).

- **Adding.** Settings > Extensions > Add an extension takes a folder from Files that holds an unpacked extension (its `manifest.json`), or a `.zip` of one, which WebKit reads as it is. The files are copied to `Application Support/SID/Extensions`. Before it is added, a question lists the permissions and sites it asks for and offers "Allow on every site it asks for" or "Only on sites I choose". The list and the person's choices are in `extensions.json`; WebKit keeps what each extension stores, under the context's fixed unique identifier and `webkit-extension://<id>/` base URL.
- **Running.** One persistent `WKWebExtensionController` is put on every regular tab's web view (`BrowserStore.makePage`), never on a private tab's. Its permissions are what the extension asks for; its sites are all it asks for, or only the hosts the person allowed. The regular tabs are told to WebKit as they open, change address, title or load state, come forward and close (`ExtensionTabs.swift`, from the store's published state); while the private set is in front nothing is told.
- **Using.** The page menu lists the extensions that are on: a switch allows one on the site in front (when it acts on chosen sites and asks for that site), and its button runs the extension's action; a popup opens as a sheet. Settings lists each extension with a switch; a tap shows its version, words, permissions, where it may act (the allowed sites can be swiped away), its own settings page and Remove (which deletes its files and what it stored). When an extension asks for more at run time, the system alert asks the person, and a yes is kept.
- **Limits.** One window of tabs; no pinned, muted or reader-mode state for the extensions; no native messaging; no keyboard commands or context-menu items from extensions; extensions never run in private tabs. Open pages pick up a new extension when they load again.

## Privacy manifests

Each bundle carries a `PrivacyInfo.xcprivacy` (in `SID/`, `ShareExtension/` and `Widgets/`; the synchronized folders copy them in):

- **No tracking** and no tracking domains, in all three.
- **Collected data (the app):** only with a Sid account, for app functionality, linked to the person, never for tracking: the email address, the account's id (User ID), and the device's id in the account with its push token (Device ID). What syncs is sealed on the device before it leaves (`crates/account`: end-to-end encrypted), so the server cannot read tabs, bookmarks, history, the reading list or sent tabs, and Apple does not count data that is not kept in a readable form. Keep the manifest and the App Store's privacy details the same (a draft of those answers: `docs/ios-app-store.md`, section 6).
- **Required-reason APIs (the app):** `UserDefaults` (`CA92.1`, the app's own settings); file timestamps (`C617.1`: the Rust core reads its own files' metadata with `stat`, `fstat`, `lstat` and `fstatat`, all inside the app's container); disk space (`E174.1`: the core's temporary-file code links `fstatfs` and `fstatvfs`). Check again with `nm -u` on the built binary when the Rust dependencies change.
- **The extensions** collect nothing and use none of those APIs, so their manifests are empty.

## Pull down for actions (optional)

Settings > (the screen's group) > Pull down for actions, off by default, turns the pull at the top of a page into Chrome's picker (`UI/Browser/PullActions.swift`): pull down and three round buttons show in the room the pull opens (new tab, reload, close tab); slide left for a new tab or right to close the tab, straight down for reload, and let go to do it (pushing back up first does nothing). A tap of the Taptic Engine marks the ready point and each change of choice. A new tab from a private tab is private. While the setting is on, the page's `UIRefreshControl` is taken off; while it is off nothing of the picker is made, and the pull is Sid's own pull-to-refresh (`RefreshMarkView`) exactly as before.

## Sid's gestures and the address bar

Besides its button and the button's menu, Sid's summary of the page comes with a shake of the phone or a two-finger pinch in on a page that is at its smallest zoom (`UI/Sid/SidGestures.swift`; WebKit's own pinch still zooms an enlarged page). Each has a switch under Settings > Sid AI, on by default. Neither works in a private tab, on the new tab page, while an address is typed or the keyboard is up, or while a menu, a sheet or the lasso is open. Words typed in the address field over a web page also offer "Ask Sid about this page" under the search row, which opens Sid's chat with them. The answers are the ones Sid's sheet gives: sentences picked from the page, with no model.

## Handoff

The page in front is offered to Handoff (`Store/PageHandoff.swift`): a Mac or an iPad signed in to the same Apple Account shows it in its Dock or app switcher and opens it there (a Mac in its default browser). Only a regular tab's `http` or `https` page is offered, never a private tab or the new tab page, and the activity follows the tab and page in front. It is offered for Handoff only, not to Spotlight or Siri suggestions. Pages handed to the iPhone the other way open in a tab (`BrowserStore.handleActivity`). Handoff needs a signed build and Handoff turned on in the system's settings on both devices.

## What is in the folders

| Path | What |
|---|---|
| `SID/Store` | `BrowserStore`: the state holder. It owns the bridge objects (`MobileBrowser`, `MobileLibrary`, `MobileShields`, `MobileHttps`, `MobileDownloads`, `MobileSync`), one `PageController` per tab, and turns what the web views report into published state. Tab order, selection and the session stay in Rust. |
| `SID/Web` | `PageController` (one tab's `WKWebView` with its navigation, UI and gesture delegates), `PageHost`, error pages, the long-press hit test, and `PageScripts` (how the app's own JavaScript is installed and what it posts back) |
| `SID/Services` | the blocker's list updater, downloads (`WKDownload`), the network monitor |
| `SID/UI/Browser`, `Tabs` | the browser screen, address bar, suggestions, menus, find bar, tab switcher, new tab page, prompts |
| `SID/UI/ReadingTools`, `PageTools`, `Input`, `Vault`, `SID/Intents` | the features added in 1.13 (next section): reading tools, page tools, voice search and the code scanner, saved passwords, addresses and cards, App Shortcuts |
| `SID/UI/Extensions` | web extensions (`WKWebExtension`, iOS 18.4 and later): adding, the controller and its tabs, the menu rows and Settings |
| `SID/UI/PageWatch` | watching pages for changes: the menu rows, the Settings list, the checks and their notifications |
| `SID/UI/Library`, `Settings` | bookmarks, history, reading list, downloads, Settings, and the sync screens (hidden while `syncEnabled()` is false) |
| `SID/UI/Design`, `Agent`, `Sid` | the palette, icons and sheets, and the Liquid Glass helpers (`SidGlass*.swift`, `SidSurface.swift`); the Agent mode demo (night colours, `AgentGlass.swift`); Sid's page chat and the lasso |
| `SID/Resources`, `SID/Assets.xcassets` | `en.lproj` and `ko.lproj`: `Localizable.strings`, `.stringsdict` (plurals) and `InfoPlist.strings` (generated, see below); the app icon (a placeholder) |
| `ShareExtension` | the "Open in Sid" extension |
| `Widgets` | the Home Screen and Lock Screen widgets |
| `SIDTests` | unit tests, hosted by the app (see Tests) |
| `Generated` | UniFFI output and the Rust libraries (git-ignored) |
| `tools` | `sync_strings.py` and the iOS-only strings |
| `Signing` | the default-browser entitlement, ready to switch on |
| `Common.xcconfig`, `Build.xcconfig`, `Share.xcconfig`, `Widgets.xcconfig` | build settings (shared, app, share extension, widgets) |

`SID.xcodeproj` uses synchronized folders for `SID/`, `ShareExtension/` and `Widgets/`: a new Swift file or resource in those folders is part of the target without editing the project.

## Tests

```sh
xcrun simctl list devices available            # pick an iPhone simulator
xcodebuild test -project apps/ios/SID.xcodeproj -scheme SID -destination 'platform=iOS Simulator,name=<a device from the list>' CODE_SIGNING_ALLOWED=NO
```

or Product > Test (Cmd-U) in Xcode. `SIDTests` is hosted by the app, so the app starts in the Simulator while they run. They cover the order of address-bar suggestions (the Android cases), the load-error mapping, the long-press hit test, both word tables with their plurals (every key in both languages, same placeholders, Korean really Korean), and a smoke test of the generated bindings and the Rust library (tabs and private tabs, address rules, bookmarks and history across a restart, HTTPS-first, error page escaping, download names, the blocker, and the signed-out sync entry points). `xcodebuild build-for-testing` compiles them. `AgentMissionTests` runs one mission of the agent from the request to the answer: the harness in the Rust library, the bridge and the agent's page on a real `WKWebView`, with a model server that speaks OpenAI's chat API and the page it works on both served inside the test (`LocalModelServer`), so nothing leaves the device. Run it alone with `-only-testing:SIDTests/AgentMissionTests`; it passed on the iPhone 17 Simulator (Sid 1.61.3, about 7 s). The other classes have not been run. The rules behind the bridge are tested in Rust: `cargo test -p mobile-bridge`.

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

While a regular tab is in front, a server-sent event prompts a refresh. The app also polls every 30 seconds and asks iOS for periodic background refreshes. iOS chooses when those background jobs run. The foreground stream stops in private mode and when the app goes to the background. Mobile sync covers the four collections above.

The server field starts with the build's `SID_SERVER_URL` (Common.xcconfig: `https://helpmesid.com`, the server the Mac's release offers). Create account takes an invite code for a server that asks for one. Delete account (signed in) asks for the password and deletes the account and everything its server holds; what is on the phone stays. An account made with Google has no password: deleting it takes a fresh Google sign-in instead.

**Continue with Google** shows above the form when the build carries Sid's iOS client (`SID_GOOGLE_IOS_CLIENT_ID` in Common.xcconfig; how to make it is in `docs/google-client.md`). A Google account without a Sid account is offered one (this iPhone makes its keys and shows the recovery key once); an account that exists lets the iPhone in without its key, which comes from another device of the account after the person compares the six digits on both, or from the recovery key or the password. Other devices' requests for the key, and a deletion asked for on the website, appear as sheets over the browser while the app is open (Face ID before the key leaves or the account goes); with push on, a notification says so while it is closed.

**Push for sent tabs** (builds with `SID_CAPABILITIES` push or browser, `Store/AccountPush.swift`, `SIDAppDelegate.swift`). While signed in with "notify me of received tabs" on, the app asks APNs for a token and hands it to the server; with the switch off it takes it back. A tab sent here then makes the server send a push in the app's own words (`ios_push_title`, `ios_push_body`, named by key) with nothing of the tab in it, so it shows even when Sid is not running. When iOS also wakes Sid for it (`content-available`, the `remote-notification` background mode), the account reads its inbox and puts a notification with the page's title and host in place of the plain one. A tap on either opens the tab. The server needs the team's APNs key (`sid-server/docs/deploy.md`, section 7).

## Reading, page tools, tabs, input and the vault

These were added in 1.13 and are written to be taken out one by one: each has its own folder and meets the rest of the app in a few places (`ReadingToolsLayer`, `PageToolsLayer`, `VaultLayer` and `InputLayer` in the browser screen, one group each in the page menu and in `SettingsExtraGroups`, and a lazy owner on `BrowserStore`). The scripts they need are listed in `ScriptRegistry` and installed on every web view by `WebConfiguration` in the app's own content world (`WKContentWorld.defaultClient`): a page cannot see their variables or the channels they post to.

- **Reading tools** (`UI/ReadingTools`). Find in page with a count ("3 of 12", next, previous) marks matches with the CSS Custom Highlight API and falls back to `WKWebView.find` (no count) where the API is missing. Reader view finds the article, shows a cleaned copy and hides the page, so leaving gives the page back as it was. Read aloud uses `AVSpeechSynthesizer` (and the `audio` background mode, so it goes on with the screen locked). Translation uses the system's Translation framework (iOS 18 and later, on device; the system asks to download a language the first time).
- **Page tools** (`UI/PageTools`). Print and Save as PDF, a screenshot of the whole page, a preview of what a pressed link leads to (a web view that keeps nothing and runs no script), files a page makes itself (`blob:` and `data:` downloads), hiding of cookie banners with a compiled content rule list (Sid never presses a button on them) and a switch for WebKit's warning about dangerous sites.
- **Tabs** (`Store/TabExtras*`, `UI/Tabs`). Tab groups with a colour and a name, tabs unused for a day, a week or a month closed into an archive, a Face ID lock for the private tabs (the switcher shows a lock, and the app switcher's snapshot is covered while a private tab is in front), and a "Rearrange tabs" mode of the switcher (drag and drop). The groups and the archive are kept by the app in `tab-extras.json`: the mobile bridge does not expose browser-core's own groups yet. Tab order stays in Rust.
- **Input** (`UI/Input`, `SID/Intents`). Voice search (`SFSpeechRecognizer`; in a private tab only on the device, or not at all), a scanner for QR and bar codes (`AVCaptureMetadataOutput`; a code can also come from a photo) that warns about links that are not encrypted, are written with look-alike letters, are a number, or hide the site behind a user name. Both start from the address field, the new tab page and the page menu. App Shortcuts (New tab, New private tab, Scan a code, Search by voice) show in Siri, Spotlight, the Shortcuts app, the Action button and the Home Screen icon's long-press menu; Search and Open a link are actions in the Shortcuts app. They open `sid://` links that `BrowserStore.handleIncoming` already understands (`scan` and `voice` are new).
- **Vault** (`Store/Vault*`, `UI/Vault`). Passwords, addresses and payment cards, each one Keychain item (`kSecAttrAccessibleWhenUnlockedThisDeviceOnly`, not synchronizable), opened in Settings and filled into forms only after Face ID, Touch ID or the passcode (kept for a minute, dropped when the app leaves the screen). A password is offered only on the very site it was saved for (never a sibling subdomain) and only over HTTPS, and is never offered for saving in a private tab. The security code of a card is never recognised, filled or kept. A device without a passcode cannot use the vault. There is no sync of these items, and no "save this address or card" from a form: add them in Settings.

## Liquid Glass

On iOS 26 and later the app's own surfaces are the system's Liquid Glass (`glassEffect`); before that every surface is drawn as it always was (a flat colour, or a blur under a wash). The iOS 26 SDK is named only in `SID/UI/Design/SidGlass.swift`. Everything else goes through its helpers (`sidGlass`, `sidPane`, `SidGlassGroup`, `sidGlassID`) or the wrappers made on them: `SidSurface.swift` for what floats over the page, `AgentGlass.swift` for Agent mode. Each helper takes the old look as its `fallback`, so a change to the look is a change to those files.

- **Browser.** On a phone the page runs behind the bars and the bars have no ground of their own: the address pill, Sid's button and the toolbar (a capsule with its five buttons) are glass over the page, and what lies behind the system's bars is the page colour. The find bar, the toast, the little pill that stands for hidden bars, menus and popovers, the address field and the keys over the keyboard, the sheets' buttons, the Library's and Settings' buttons and fields, and Sid's chat controls are glass as well. The chosen segment of the tab switcher and the open list of the Library are a lens of glass that flows to the next one; the new tab page has soft, slowly moving pools of colour behind its glass search pill, tiles and cards. An iPad's bar (`WideBar`) is unchanged, and so are the system's own sheets, which iOS draws as glass itself.
- **Agent mode.** Night colours and layout are kept. Cards, pills, buttons, the top bar, the dock (its selection is a lens of glass that slides between its places), the sheets, the lock screen and the slide to confirm are glass tinted with the colour they had. A pane inside a sheet or a popover is a frosted plate, not glass again (`agOnGlass`): glass over glass turns muddy. The panes of a screen come in one after the other with a small spring (`agAppear`).
- **Motion.** With Reduce Motion on, the springs become short fades and the new tab page's colour pools stand still. Reduce Transparency is the system's: glass turns into frosted material by itself.

## Known limits

- Geolocation: WebKit asks for it itself and keeps its own choice, so Settings > Site permissions lists only camera and microphone decisions made in Sid.
- Text size uses the page zoom (`pageZoom`), the same meaning as desktop's zoom.
- Private tabs share one non-persistent website data store; it is dropped when the last private tab closes. Files downloaded in a private tab are kept and listed, as on Android.
- Not done: Spotlight for the current page, Control Center controls, and a VPN or IP hiding. Passkeys wait for Apple's browser entitlement (see Default browser). Quick actions on the icon come from App Shortcuts, not from a scene delegate, so the SwiftUI scene's `onOpenURL` and default-browser handling stay as they were.
- The 1.13 features and the Liquid Glass look (1.14) were written without Xcode: they parse, but have not been built or run. Where an API is new (the Translation framework, the CSS Custom Highlight API, `glassEffect` on iOS 26) the code checks availability and falls back. The glass look needs a look on a real iOS 26 device: tints, the size of the toolbar capsule and the strength of the new tab page's colour pools are first guesses.
