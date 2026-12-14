# Sid for iPhone: from a development build to the App Store

What is left between the iPhone app and the App Store, in order, and who does each step. The code side is done up to
what can be done without the Apple account: signing for a paid team, push, passkeys behind Apple's entitlement, the
privacy manifests, account deletion, and a script that archives and exports. Everything that signs in to Apple, makes
a key or a certificate, uploads, or submits is the owner's, step by step.

State on 2026-12-11: the app is built for the device and the Simulator (unsigned) and a Release archive of all three
targets builds; none of it has been run. The owner's iPhone runs development builds signed by the free personal team
K4P3LXTCJ6 ("Omni Knight"): its profiles last 7 days and it cannot use push, entitlements or the App Store. Xcode on
the owner's Mac is signed in to that team only.

## 1. Decisions

Decided by the owner on 2026-12-11: Sid for iPhone ships from the paid team **MKYG9C684S** with the bundle id
**`org.sid.browser`** (the extensions: `org.sid.browser.share`, `org.sid.browser.widgets`). Both are the defaults in
`apps/ios/Common.xcconfig`.

1. **The team.** MKYG9C684S signs and notarizes the Mac app too. Its Developer ID certificate reads "Thomas Fowler
   (MKYG9C684S)", which looks like an Individual account. If so:
   - the App Store shows that person's name as the seller;
   - Apple's forms (the browser entitlement) and agreements are the Account Holder's, that person's, to send;
   - only the Account Holder has Certificates, Identifiers & Profiles: an Individual team has no other members (the
     up to 50 App Store Connect users the holder may add are not team members). So the App IDs, the APNs key and
     Xcode's sign-in for this team are that person's; anyone else signs through an App Store Connect API key of the
     team with the Admin role (section 2), or installs through TestFlight;
   - the Mac's passkey entitlement may be asked for only by the Account Holder of an organization's account (Apple's
     page for `com.apple.developer.web-browser.public-key-credential`, read 2026-12-11), so the Mac app's passkeys
     wait for an Organization account. The iPhone's default-browser entitlement, which brings the iPhone's passkeys,
     names no such condition (section 4);
   - the owner decided on 2026-12-11 to make MKYG9C684S an organization team for that entitlement (the steps, the
     company it needs and the request's text: `docs/passkeys.md`, "Becoming an organization"). A conversion keeps the
     Team ID (Apple Developer Support on the forums, thread 853310, October 2026), so `org.sid.browser`, the App
     Store Connect record and the signing settings here stay as they are, with no app transfer; the seller becomes
     the company's legal name. But one team reported that while its conversion was pending it could not upload builds
     or publish, for weeks (thread 840600, August 2026). So send the iPhone app for review before the Account Holder
     files the conversion, or plan for the wait.
2. **The bundle id, and the free team's hold on it.** Xcode registered `org.sid.browser`, `.share` and `.widgets` as
   App IDs of the free team K4P3LXTCJ6 when it signed the development builds, and a bundle id belongs to one team only:
   while that lasts, the paid team is refused them ("An App ID with Identifier ... is not available"). A personal team
   cannot delete its App IDs (it has no Certificates, Identifiers & Profiles). Apple's engineer on the developer forums
   (DTS, November 2026, thread 855896) recalls that an App ID "will become free once the last provisioning profile that
   uses it expires", without being sure, and calls a new id the easiest path. So:
   - **Build nothing more with the free team under these ids.** Each such build makes a fresh 7-day profile and keeps
     the hold. The free team's profiles end on 2026-12-15 at 20:09 UTC (app, share; the development build on the
     iPhone stops opening then) and on 2026-12-18 at 01:25 UTC (widgets). A free-team build before then takes an id of
     its own in `Local.xcconfig` (section 2) and installs beside the old one as another app.
   - **From 2026-12-18 (UTC)**, the paid team's Account Holder: developer.apple.com, Certificates, Identifiers &
     Profiles, Identifiers, +, App IDs, App: Explicit `org.sid.browser`, with Push Notifications ticked. If Apple takes
     it, add `org.sid.browser.share` and `org.sid.browser.widgets` the same way with nothing ticked (or let the first
     signed build add them, section 2).
   - **If Apple still refuses it** some days later: ask Developer Support (membership and account) to release it from
     the personal team (forum reports from earlier years say it would not), or take a new id under a domain you hold,
     for example `com.acornapply.sid`. Then only `SID_BUNDLE_ID` in `Common.xcconfig` and `SID_APNS_TOPIC` on the
     server change.
   - Delete the free team's Sid from the iPhone before the paid team's first build goes on it: iOS does not update an
     app with one signed by another team (Xcode says the application identifier does not match), and the app's data
     goes with it. A signed-in Sid account brings the bookmarks and tabs back.

   The Mac app has the same bundle id (`crates/desktop/src/update.rs`, `BUNDLE_ID`). Its Developer ID signature needs
   no App ID, so the free team's hold never touched it; but the Mac's passkey entitlement needs the App ID
   (`docs/passkeys.md`), so its registration waits on the same hold. One registration of `org.sid.browser` serves
   both apps. Handoff to the Mac uses the web activity type and needs no shared id. Because of the shared id, keep
   the iPhone app off Apple silicon Macs (section 5).
3. **The name on the store.** App names are unique on the App Store and "Sid" is probably taken. Keep two others ready
   (for example "Sid Browser", "Sid: Private Browser"). The name under the icon stays "Sid" (`CFBundleDisplayName`).

## 2. Signing settings

`apps/ios/Common.xcconfig` carries Sid's own team and bundle id (`DEVELOPMENT_TEAM = MKYG9C684S`,
`SID_BUNDLE_ID = org.sid.browser`), and the project file pins no team, so one setting signs all four targets. The
git-ignored `apps/ios/Local.xcconfig` overrides them for a development setup. Set the team in these files, not in
Xcode's Signing & Capabilities tab: Xcode writes a team picked there into the project file, where it wins over both.

- **The paid team, once it holds `org.sid.browser` (section 1).** Xcode signs for it with the Account Holder's Apple
  ID (Xcode > Settings > Accounts; today Xcode here knows only the free team). Anyone else builds from the command line
  with the team's App Store Connect API key, if the key has the Admin role (`tools/archive.sh`, or xcodebuild with
  `-allowProvisioningUpdates -allowProvisioningDeviceRegistration` and the key's `-authenticationKey...` flags for a
  development build to a connected iPhone), or installs the build through TestFlight. Keep in `Local.xcconfig` only

  ```
  SID_CAPABILITIES = push
  ```

  (without the file, the build has no push). The first signed build registers any missing ids (and, from Xcode, the
  iPhone) with the team, turns on Push Notifications for the app's id and makes the profiles.
- **The free team, until then:** no push, 7-day builds, and an id of its own, so that the hold on `org.sid.browser`
  can end:

  ```
  DEVELOPMENT_TEAM = K4P3LXTCJ6
  SID_BUNDLE_ID[sdk=iphoneos*] = org.sid.browser.dev
  ```

  `[sdk=iphoneos*]` limits the id to device builds: the simulator needs no profile, so simulator builds keep
  `org.sid.browser` (and its data, and the `xcrun simctl launch booted org.sid.browser` lines in the code's comments).
  A `Local.xcconfig` with the free team and no `SID_BUNDLE_ID` builds `org.sid.browser` for a device and renews the
  hold. `tools/archive.sh` is not affected: it passes Common.xcconfig's team and id on the command line, and they win
  over this file.

`SID_CAPABILITIES` says what the team may sign (Common.xcconfig): `none` (a free team, no entitlements), `push`
(Signing/Push.entitlements: send-tab pushes), `browser` (Signing/Browser.entitlements: push, the default browser and
passkeys, once Apple grants the entitlement). The app reads the same setting (`SidCapabilities`) and never offers what
its signature lacks. `tools/archive.sh` signs with the paid team through Xcode's account, or through the App Store
Connect key given to it.

## 3. The APNs key, for sent tabs (the paid team's Account Holder)

1. developer.apple.com > Certificates, Identifiers & Profiles > Keys > +: a name, tick **Apple Push Notifications
   service (APNs)**, Continue, Register, Download `AuthKey_<KEY ID>.p8`. Apple lets it be downloaded once. One key
   serves every app of the team, sandbox and production.
2. It is a secret. It goes to the sync server only: `SID_APNS_KEY_FILE` (the file, mounted read-only),
   `SID_APNS_KEY_ID`, `SID_APNS_TEAM_ID` (MKYG9C684S), `SID_APNS_TOPIC` (`org.sid.browser`) in the server's environment
   (`sid-server/docs/deploy.md` section 7). The sender is on sid-server's branch `feat/apns-sender`, not deployed.
3. Do not use `sid/secrets/AuthKey_*.p8` for this: that is an App Store Connect API key (notarization, and the other
   app "HIDEA AI" uses it too). Never revoke or rotate it.

## 3a. Sign in with Apple (the paid team's Account Holder)

The account page offers Sign in with Apple before Google (review guideline 4.8; `sid-server/docs/federated-sign-in.md`
4.9). A paid-team build carries the entitlement (`Signing/Push.entitlements`, `Signing/Browser.entitlements`); a
free-team build does not, and the button hides.

1. **The App ID**: Identifiers > `org.sid.browser` > tick **Sign in with Apple** > Configure: **Enable as a primary App
   ID**, and **Server-to-Server Notification Endpoint** `https://browser.acornapply.com/v1/auth/apple/notifications`
   (Apple requires it of developers based in Korea since 2026; the account server's answer to it is
   `sid-server/docs/federated-sign-in.md` 4.10). Done, Save. With an App Store Connect key the archive's
   `-allowProvisioningUpdates` can tick the capability itself, but not give the endpoint.
2. **The key, for the account server**: Keys > +: a name, tick **Sign in with Apple**, Configure: primary App ID
   `org.sid.browser`, Save, Continue, Register, Download `AuthKey_<KEY ID>.p8` (once). The APNs key of section 3 may be
   the same key with both ticked. It is a secret and goes to the sync server only: `SID_APPLE_KEY_FILE` (the file, mode
   600, readable by the service's user), `SID_APPLE_KEY_ID`, `SID_APPLE_TEAM_ID` (MKYG9C684S), and
   `SID_OIDC_APPLE_CLIENT_IDS=org.sid.browser` (`sid-server/docs/deploy.md`). With it the server revokes an account's
   Apple tokens when the account is deleted, which Apple asks of an app that offers Sign in with Apple.
3. Sign in with Apple needs no review form; App Review checks it with the build.

## 4. The browser entitlement: default browser, and passkeys with it (owner, Account Holder)

Request it with Apple's form: https://developer.apple.com/contact/request/default-browser-entitlement/ (Apple's page:
https://developer.apple.com/documentation/xcode/preparing-your-app-to-be-the-default-browser). The same form offers
the app-installation entitlement (`com.apple.developer.browser.app-installation`, installing apps from the web where
the law allows it); Sid does not need it. Send it once `org.sid.browser` is the paid team's (section 1): the granted
entitlement shows on that App ID.

How Sid meets Apple's criteria:

| Apple's criterion | Sid |
|---|---|
| HTTP and HTTPS in the Info.plist's URL schemes | `SID/Info.plist`, `CFBundleURLTypes` |
| No `UIWebView` | `WKWebView` only |
| On launch: a field for a URL, search, or bookmarks | the start page: the address field with suggestions, and the bookmarks |
| An http(s) URL opens directly, with no redirect, onboarding or other content | `BrowserStore.handleIncoming` opens it in a tab |
| May warn about phishing | WebKit's warning, with a switch |
| None of `NSPhotoLibraryUsageDescription`, `NSLocationAlways…`, `NSHomeKit…`, `NSBluetoothAlways…`, `NSHealth…` | none; only `NSPhotoLibraryAddUsageDescription` and `NSLocationWhenInUseUsageDescription` |
| Claims no Universal Links | no associated domains |

A description for the form (edit as you like):

> Sid is a web browser for iPhone and iPad built on WKWebView. On launch it shows an address field with search
> suggestions and the person's bookmarks. Any http or https link it is handed opens directly in a tab, with no
> onboarding or redirect. It blocks ads and trackers with WebKit content rules, tries HTTPS first, has private tabs
> that Face ID can lock, reader mode, translation, find in page and read aloud, and syncs bookmarks, history and open
> tabs end to end encrypted with Sid for Mac. It does not use UIWebView, claims no Universal Links, and asks for the
> camera, the microphone and the location (while in use) only when a page or the person does.

**Passkeys.** Apple's separate passkey entitlement (`com.apple.developer.web-browser.public-key-credential`, form
"macOS Browsers Passkeys") exists for macOS and Mac Catalyst only, and only an organization's Account Holder may ask
for it. For an iOS browser an Apple engineer wrote on the
developer forums that the default-browser entitlement is all it needs: WKWebView then answers WebAuthn (passkeys and
security keys) for any site. So there is nothing more to ask for the iPhone. Developers have also reported that on iOS
26.2 non-Safari browsers saw `isUserVerifyingPlatformAuthenticatorAvailable()` answer false; test on the iOS of the day.

When Apple grants it: the entitlement appears as a managed capability on the app's id (Identifiers > the app >
Additional Capabilities). Set `SID_CAPABILITIES = browser`. Some developers report that automatic signing does not
pick a managed capability up; then make the provisioning profile by hand on the portal. Check: Settings > Apps >
Default Apps > Browser App lists Sid; a passkey sign-in works on https://webauthn.io.

## 5. The App Store Connect record (owner)

Apps > + > New App: iOS; the name; primary language English (U.S.), add Korean; the bundle id `org.sid.browser` (the
form lists only ids the team has registered, section 1); SKU `sid-ios`.

- **Category:** Utilities (browsers usually are; the app says `public.app-category.utilities`), Productivity second.
- **Age rating:** answer that the app gives unrestricted web access; Apple then gives it its highest age band.
- **Price:** free. **Availability:** as you like, but untick "iPhone and iPad Apps on Apple Silicon Macs" (Pricing
  and Availability): the Mac app has the same bundle id, and macOS keys the default browser and the privacy
  permissions by it.
- **Privacy Policy URL (required)** and **Support URL (required):** pages to publish, for example on
  browser.acornapply.com (a draft of the policy is in section 7).
- **Export compliance:** `SID/Info.plist` says `ITSAppUsesNonExemptEncryption = NO`. Sid also encrypts synced data
  end to end with its own code (`crates/account`: ChaCha20-Poly1305, X25519, HKDF, Argon2), beyond the system's TLS.
  Check Apple's questions against that before the first upload; if the answer is that the app uses standard
  encryption algorithms of its own, set the key to `YES` and answer so (mass-market encryption; the U.S. rules may ask
  for a yearly self-classification report). This is a legal answer, the owner's to give.
- **App Review notes:** the browser needs no account. To try sync: Settings > Sid Account, server
  https://browser.acornapply.com, and a test account made for Apple (email and password, plus the invite code if the
  server asks for one). Say that push needs a signed-in account with "notify me of received tabs" on.

## 6. App Privacy answers (draft for App Store Connect)

They must match `SID/PrivacyInfo.xcprivacy`. Apple counts as collected only what leaves the device and is kept in a
readable form; the open web the person browses is not the app's collection.

- Does the app collect data? **Yes**, and only when the person signs in to a Sid account:
  - Contact Info > **Email Address**: App Functionality; linked to the user; not used for tracking.
  - Identifiers > **User ID** (the account's id): App Functionality; linked; no tracking.
  - Identifiers > **Device ID** (the device's id in the account, and its push token when notifications are on):
    App Functionality; linked; no tracking.
- Not collected: bookmarks, history, open tabs, the reading list and sent tabs (sealed on the device end to end; the
  server holds ciphertext it cannot read); passwords, addresses and cards (this device's Keychain only); location,
  camera, microphone and speech (used on the device, or by a page the person allows); search words (they go to the
  search engine the person chose, not to Sid); no crash reports or analytics on iOS; no third-party SDKs.
- Tracking: **No**.

## 7. A privacy policy to publish (draft)

> **Sid for iPhone and iPad: privacy.** Sid is a web browser. Without an account, nothing about you or what you
> browse is sent to us. Pages you open, searches you make and the filter lists Sid downloads go straight to those
> sites. If you sign in to a Sid account (optional), the account server keeps your email address, your account and
> device ids, your devices' names and, if you turn on notifications for received tabs, a push token. Your bookmarks,
> history, open tabs, reading list and sent tabs are encrypted on your device before they leave it, with keys the
> server never has: we cannot read them. Saved passwords, addresses and cards stay in your device's Keychain and are
> never synced. We do not track you, show ads or sell data. You can delete your account in the app (Settings > Sid
> Account > Delete account), which deletes everything the server keeps for it. Contact: <an address>.

## 8. Icons and screenshots (owner makes)

- **App icon:** 1024 x 1024 PNG, square (iOS rounds the corners), no transparency.
  `SID/Assets.xcassets/AppIcon.appiconset/AppIcon.png` is a placeholder of that size. For iOS 26's look, optionally an
  Icon Composer `.icon` file (layers, with dark, clear and tinted looks), or dark and tinted variants in the asset
  catalog.
- **Screenshots** (portrait, PNG or JPEG, 1 to 10 per set):
  - iPhone 6.9-inch: 1320 x 2868 (or 1290 x 2796). Required; Apple scales it for smaller iPhones.
  - iPad 13-inch: 2064 x 2752 (or 2048 x 2732). Required, because the app runs on iPad.
  - English, and Korean if you want the Korean page to show Korean screens.
  - Suggested: the start page, a page with the bars, the tab switcher, private tabs with Face ID, reader view, Sid's
    summary sheet, the privacy settings.
- **Text, in English and Korean:** subtitle (30 characters), promotional text (170), description (4000), keywords
  (100), what's new.

## 9. Archive, TestFlight, review

1. `apps/ios/tools/archive.sh` builds the device library, archives with the team and capabilities, and exports
   `target/ios/<version>-<build>/SID.ipa` for App Store Connect. Nothing is uploaded. It signs with the team, bundle id
   and account server of `Common.xcconfig`, never those of `Local.xcconfig`; the environment may set others
   (`SID_IOS_TEAM`, `SID_IOS_BUNDLE_ID`, `SID_IOS_SERVER_URL`) and `SID_IOS_CAPABILITIES` (push by default), and
   optionally an App Store Connect key (`ASC_KEY_PATH`, `ASC_KEY_ID`, `ASC_ISSUER_ID`) so that xcodebuild may register
   ids and make profiles without Xcode's sign-in. The first run makes the distribution profiles on Apple's side: the
   owner's step.
2. `apps/ios/tools/archive.sh --upload` sends the build to App Store Connect. After Apple's processing it shows in
   TestFlight: internal testers (the team) install it at once, external testers after a beta review.
   - **Automatically**: `.github/workflows/testflight.yml` does this on the release Mac after a merge to `main` that
     changes the iPhone app (its code, `crates/mobile-bridge`, `crates/account`, `crates/browser-core`,
     `crates/profile-sync`). The owner agreed on 2026-12-13 that the yes to the merge is the yes to that upload. It
     needs a Sid-only App Store Connect API key on the runner (`docs/release-runner.md`); it fails, uploading nothing,
     without one. A build number App Store Connect has had fails the job too: every product commit raises
     `CURRENT_PROJECT_VERSION`, so a new merge has a new one.
   - **By hand**: the owner's go-ahead each time.
3. Submit for review with the listing, the privacy answers and the notes above: always by hand in App Store Connect,
   with the owner's go-ahead.
4. **Before the first submission: Sign in with Apple** (owner's decision, 2026-12-13). App Review guideline 4.8 asks an
   app whose account can be made with Google to offer a login that can keep the email private too; Sid's own email and
   password cannot. With Sign in with Apple, an account deleted in the app must also revoke its Apple tokens (Apple's
   REST API), which needs a Sign in with Apple key from the Account Holder.

## 10. What the code already has for review

- Privacy manifests in all three bundles; required-reason APIs checked with `nm -u` on the built app (UserDefaults,
  the stat family, `fstatfs`/`fstatvfs`).
- Purpose strings for the camera, the microphone, speech, Face ID, location while in use, saving photos and the local
  network, in English and Korean.
- Background modes: fetch (sync and watched pages), audio (read aloud keeps reading), remote-notification (sent tabs).
- An account made in the app can be deleted in it.
- Pages are drawn by WebKit (guideline 2.5.6); no tracking, ads or analytics SDKs.
