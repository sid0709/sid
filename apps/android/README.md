# Sid for Android

A browser for Android written in Kotlin with Jetpack Compose (Material 3). Pages are drawn by the system WebView. Tabs, bookmarks, history, the reading list, settings, ad and tracker blocking, HTTPS-first and the download list live in the same Rust core as Sid for desktop (`crates/mobile-bridge`, reached through UniFFI and JNA).

Application id `org.sid.browser`, minSdk 26 (Android 8.0), compileSdk and targetSdk 35. English and Korean.

**Status.** There was no JDK, Android SDK or emulator where this code was written. Nothing in `apps/android` has been compiled or run on Android; it was written against the platform and AndroidX documentation. Expect to fix a few compile errors on the first build, and treat the manual test list below as the first real test.

## Prerequisites

- JDK 17. It must be the JDK that runs Gradle: the build asks for a Java 17 toolchain and cannot download one.
- Android SDK with platform 35 (`platforms;android-35`), build-tools 35.0.0 and platform-tools (`adb`). Set `ANDROID_HOME`, or put `sdk.dir=/path/to/Android/sdk` in `apps/android/local.properties` (the file is git-ignored).
- Android NDK r27 or later. r28 or later is better: its default linking makes libraries ready for devices with 16 KB memory pages (JNA 5.17.0, the version used here, has the matching fix for its own library). cargo-ndk finds the newest NDK that Android Studio installed; otherwise set `ANDROID_NDK_HOME`.
- Rust, with the Android targets: `rustup target add aarch64-linux-android x86_64-linux-android`.
- `cargo install cargo-ndk` (3.x or 4.x: `prepare.sh` uses the long `--platform` flag, which both understand).
- Gradle 8.14. Android Gradle Plugin 8.11.1 needs 8.13 or newer, and Kotlin 2.2.0's documented range ends at 8.14. The repository has no Gradle wrapper. Either run `gradle wrapper --gradle-version 8.14` once inside `apps/android` (this needs any Gradle install), or open the `apps/android` folder (not the repository root) in Android Studio Narwhal (2025.1.1) or later, which sets Gradle up for you.

A note on versions: Kotlin 2.2.0's compatibility table lists Android Gradle Plugin up to 8.10.0; 8.11.1 is listed from Kotlin 2.2.20. Newer plugin versions normally work (at most with warnings). If Gradle complains, raise the three Kotlin plugin versions in `build.gradle.kts` to 2.2.20 or later.

## Build and install

```sh
apps/android/prepare.sh arm64-v8a      # a phone; use x86_64 for an emulator on an Intel or AMD computer
cd apps/android
./gradlew :app:assembleDebug
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

`prepare.sh` builds `mobile-bridge` for this computer to generate the Kotlin bindings (`app/build/generated/sid/kotlin/uniffi/sid_mobile/sid_mobile.kt`), then cross-compiles `libsid_mobile.so` for the chosen ABI into `app/build/generated/sid/jniLibs/<abi>/`. Run it once per ABI you want in the APK. The APK carries only `arm64-v8a` and `x86_64`.

Both outputs live under `app/build/`, which git ignores and `./gradlew clean` deletes. After a fresh clone, or after `clean`, run `prepare.sh` again. The error `Unable to load library 'sid_mobile'` means the `.so` for the device's ABI is missing.

## Tests

```sh
./gradlew :app:testDebugUnitTest
```

Four JUnit 4 test classes in `app/src/test/java/org/sid/browser/` cover the helpers that have no Android types: the desktop user agent (`DesktopAgent`), the load-error codes (`WebErrors`), the download status values (`DownloadStatus`) and the order of address-bar suggestions (`SuggestionRows`). They have not been run.

## Release build and signing

Signing is read from four environment variables. Only when all four are set does the release build use them; otherwise the release APK is signed with the debug key, so it installs but must not be distributed.

```sh
keytool -genkeypair -v -keystore /secure/place/sid-release.jks -alias sid \
        -keyalg RSA -keysize 4096 -validity 10000     # keytool asks for the passwords
export SID_ANDROID_KEYSTORE=/secure/place/sid-release.jks   # an absolute path
export SID_ANDROID_KEYSTORE_PASSWORD=...
export SID_ANDROID_KEY_ALIAS=sid
export SID_ANDROID_KEY_PASSWORD=...
./gradlew :app:assembleRelease -PsidVersionName=0.3.0 -PsidVersionCode=3
```

The APK is `app/build/outputs/apk/release/app-release.apk`; `./gradlew :app:bundleRelease` makes an app bundle for Google Play. `sidVersionName` and `sidVersionCode` default to `0.2.0` and `2`; the version code must grow with every release. Keep the keystore out of git (`apps/android/.gitignore` ignores `*.jks` and `*.keystore`), and put the four values in CI secrets.

Release builds shrink code and resources with R8. `app/proguard-rules.pro` keeps the UniFFI bindings and JNA, which reach each other by name through reflection.

## Setting Sid as the default browser

Sid declares the intent filters Android's browser role asks for (`VIEW` with `BROWSABLE` and `DEFAULT` for `http` and `https`). Either use Settings, Apps, Default apps, Browser app on the device (the path differs a little between makers), or use Sid's own Settings, Default browser, which opens the system dialog (Android 10 and later) or the default apps screen (Android 8 and 9).

## How it is built

- Rust owns what a browser remembers: tab order, selection and the saved session (`MobileBrowser`), bookmarks with folders, history, the reading list, settings, site permissions and text sizes (`MobileLibrary`), the blocker (`MobileShields`), HTTPS-first (`MobileHttps`), the download list (`MobileDownloads`) and account and sync (`MobileAccount`, `MobileSync`).
- Android owns one `WebView` per tab, kept until the tab is closed. Switching tabs detaches and attaches the same view; rotation does not recreate it (`android:configChanges`). Each page change is reported to Rust with `committed(...)`.
- Private tabs use their own `androidx.webkit` profile, named `private`: cookies, storage and cache are apart from regular tabs, and the profile is deleted when the last private tab closes. While a private tab is in front the window is `FLAG_SECURE` (no screenshots, blank recents thumbnail). Private pages are never recorded in history. If the installed WebView does not report `WebViewFeature.MULTI_PROFILE`, private tabs are hidden.
- Ads and trackers are blocked with the same lists as on desktop (EasyList, EasyPrivacy, uBlock Unbreak, cookie notices). `shouldInterceptRequest` asks the Rust engine and answers blocked requests with an empty response; a hiding script covers what the lists hide on the page. The lists are fetched at most once a day (with `If-None-Match`) and the engine is rebuilt off the main thread. Blocking can be turned off for one site from the page menu.
- HTTPS-first asks for `https://` before `http://`. If the secure load fails, a warning page offers to go on over HTTP for that site until the app ends.
- Downloads go through the system `DownloadManager` into the app's own folder; the Downloads screen shows the list Rust keeps.
- Kotlin sources are in `app/src/main/java/org/sid/browser/` (state, WebView clients, downloads, blocker glue) and its `ui/` folder (Compose screens). Resources are in `app/src/main/res/`; every visible word is a string resource with a Korean translation in `values-ko/`.

## Agent home (design demo)

`app/src/main/java/org/sid/browser/agent/` holds the agent mode home from the design prototype as a Compose demo: Today, Sid and Missions side by side (or swiped on a phone), the dock and composer, mission passes, the connection map, the sheets and the lock screen preview. It is UI only. The data is a fixed sample (`AgentData.kt`), the behaviours in `AgentActions.kt` only move values around, and nothing is connected to the Rust core or the agent harness yet.

- Open it from the **Agent** chip in the tab switcher, or from the extra launcher icon **Sid Agent demo**. The icon opens a list of every screen and works without the browser core.
- Open one screen directly with `adb shell am start -n org.sid.browser/.agent.AgentDemoActivity --es demo xray`. The keys are the `Scene` entries in `AgentModel.kt` (`home`, `pass`, `where`, `xray`, `ms-approve`, `ms-choose`, `lock`, `intro`, `help` and so on).
- The copy is inline English for now, not string resources. It moves to `values/` with a Korean translation in `values-ko/` when the screens get their logic.
- The package compiles against Compose 1.8 with the Compose compiler plugin (checked with Kotlin 2.4 outside Gradle). It has not been run on a device.

## Known limits

- System WebView only. There is no bundled Chromium, no extensions and no Widevine (DRM video). Safe Browsing is whatever the installed WebView does. The WebView version is the device's (Android System WebView or Chrome, updated through Google Play).
- A certificate error shows an error page with no way to go on; this is on purpose.
- Private tabs need a WebView that supports multiple profiles (roughly WebView 128 or later; the app checks at run time). Without it they are not offered.
- Account sync uses a user-supplied Sid server. The Android app and device features still need a Gradle build and a device check with that service.
- Local `file:` and `content:` pages cannot be shown in a tab: the Rust tab model only takes web addresses. The manifest still accepts `text/html` files from other apps, which the app offers to import as bookmarks.
- The Rust library is built only for `arm64-v8a` and `x86_64`.
- Host Rust compilation and Kotlin binding generation are verified. The Android Gradle build and app run remain to be checked.

## Account and sync

Open Settings, Sid account, then enter your Sid server and sign in or create an account. Save the one-time recovery key before dismissing it. Turn on each collection you want to share. The regular browser menu lists remote tabs and can send the current page, and the link menu can send a link. Received tabs stay in the account screen until opened, dismissed or expired. Notifications are optional.

OkHttp uses the platform trust store and disables redirects and cookies for account requests. Android Keystore protects the saved session. WorkManager pulls updates periodically, and Sid also syncs while the regular browser is in the foreground. Private tabs stay outside the account flow.

## Manual test list

Use a real phone with Android 8 to 15 if you can, plus the emulator for a tablet. Write down the Android version and the WebView version (Settings, Apps, Android System WebView) with any problem.

1. **First launch.** Install and open. The new tab page shows a search box, quick links (Bookmarks, History, Reading list, Downloads) and no top sites yet. Rotate the device: the tab stays and nothing reloads.
2. **Address bar, search and suggestions.** Tap the search box, type `rust`: the first row searches for it. Type `example.org`: the first row opens the address. Turn on search suggestions in Settings and type again: the engine's suggestions appear about a quarter of a second after you stop typing, and an open tab, a bookmark or a visited page are offered too. Open `https://example.org`: the bar shows only `example.org` with a lock. Open an HTTP site such as `http://neverssl.com`: it says Not secure. Tap the bar: the full address is selected.
3. **Tabs.** Open four tabs (page menu, and long-press a link). Open the tab switcher: a grid with a preview, title, site and close button on each card. Reorder by long-press and drag, close one, close all, then reopen a closed tab from the list. Check the Regular and Private counts.
4. **Private tab.** Open a private tab and sign in to a site (or just set a cookie). Open the same site in a regular tab: you are not signed in. History does not list the private pages. The recents screen shows a blank thumbnail and a screenshot is refused. Close the last private tab and open a new one: it starts empty.
5. **Find, share, open elsewhere.** Page menu, Find in page: type a word, see the count, step with next and previous, close (highlights go). Share a link that has `?utm_source=x&id=5`: the shared text is `...?id=5`. "Open in another app" offers other browsers and not Sid.
6. **Text size and desktop site.** Change the text size from the menu: the page grows in steps; another site keeps the default. Turn on Request desktop site: the site shows its desktop layout and the choice is remembered for that site; turn it off again.
7. **Long-press.** Long-press a link: a sheet with Open in new tab, Open in private tab, Copy link, Share. Long-press an image: Download image and Open image in new tab as well.
8. **Downloads.** Tap a link to a `.apk` or another program file: a warning dialog asks first. Download a normal file: progress shows on the Downloads screen and in the system notification. Open the finished file, delete it, and use Clear finished. A download from plain `http://` asks first as well.
9. **Permission prompts.** On a camera test page, allow the camera: the dialog reads "example.org wants to use your camera", then Android's own prompt follows. Try Block, microphone and location too. In a regular tab tick "Remember for this site" and revisit: no prompt. Settings, Site permissions lists the decision and can reset it. A private tab has no "remember".
10. **Error pages and HTTPS-first.** Airplane mode: an offline page. `http://nonexistent.invalid`: server not found. `https://expired.badssl.com`: a certificate page with no proceed link. Turn on HTTPS-first and open an HTTP-only site: the warning page offers to continue over HTTP, and the link works for that site only. A normal 404 shows the site's own page.
11. **Bookmarks and reading list.** Add a bookmark from the menu with the folder picker. Make a folder and a folder inside it; edit a bookmark's title, address and folder; move one; delete by swipe or menu; search. Export to HTML with the system file picker, delete the bookmarks, import the file: a message says how many were found and added. Add a page to the reading list and remove it again.
12. **History.** Visit pages, open History, search it, scroll past 50 entries (more load), delete one entry, then clear with each choice: last hour, today, all.
13. **Ads and trackers.** Open a news site: the page menu says how many requests were blocked. Turn blocking off for the site: after the reload the count is 0 and ads return. Settings, Ads and trackers: the global switch, the last check time, Update lists now (shows progress), and the list of sites turned off (turn one back on).
14. **Settings.** Change the search engine, the theme (System, Light, Dark), the suggestions switch, HTTPS-first, third-party cookies and the default text size. Clear browsing data (history, cookies and site data, cache) asks to confirm and signs you out of sites. Default browser opens the system dialog. About shows the version.
15. **Korean, tablet, other apps.** Switch the device language to Korean and walk through every screen above: no English left, no clipped text (also with the largest font size). On a tablet or a wide emulator (600 dp or more) a tab strip sits above the page and Settings is wider; rotate while a page loads and check that it is not reloaded. Make Sid the default browser, then: tap a link in another app (opens in Sid); share a URL and then plain words to Sid (a URL opens, words are searched); select text in another app and choose Search with Sid; run `adb shell am start -a android.intent.action.VIEW -d https://example.org org.sid.browser`.
