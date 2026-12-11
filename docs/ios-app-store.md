# Sid for iPhone: from a development build to the App Store

What is left between the iPhone app and the App Store, in order, and who does each step. The code side is done up to
what can be done without the Apple account: signing for a paid team, push, passkeys behind Apple's entitlement, the
privacy manifests, account deletion, and a script that archives and exports. Everything that signs in to Apple, makes
a key or a certificate, uploads, or submits is the owner's, step by step.

State on 2026-12-11: the app is built for the device and the Simulator (unsigned) and a Release archive of all three
targets builds; none of it has been run. The owner's iPhone runs development builds signed by the free personal team
K4P3LXTCJ6 ("Omni Knight"): its profiles last 7 days and it cannot use push, entitlements or the App Store.

## 1. Decisions (owner)

1. **The team.** MKYG9C684S, the paid team that signs and notarizes the Mac app, is the natural one. Its Developer ID
   certificate reads "Thomas Fowler (MKYG9C684S)", which looks like an Individual account. If so:
   - the App Store shows that person's name as the seller;
   - Apple's forms (the browser entitlement) and agreements are the Account Holder's, that person's, to send;
   - moving to an Organization account later (a company name as seller, needs a D-U-N-S number) means an app
     transfer.
2. **The bundle id.** `org.sid.browser` is registered now as an Xcode-managed App ID of the free team K4P3LXTCJ6, and a
   bundle id belongs to one team only, so the paid team may be refused it ("not available"). Either have the free team
   give it up, or take a new one under a domain you hold, for example `com.acornapply.sid`. The extensions follow it
   (`.share`, `.widgets`). The Mac app keeps its own; Handoff to the Mac uses the web activity type and needs no shared
   id.
3. **The name on the store.** App names are unique on the App Store and "Sid" is probably taken. Keep two others ready
   (for example "Sid Browser", "Sid: Private Browser"). The name under the icon stays "Sid" (`CFBundleDisplayName`).

## 2. Signing settings (owner, in the git-ignored `apps/ios/Local.xcconfig`)

```
DEVELOPMENT_TEAM = MKYG9C684S
SID_BUNDLE_ID = com.acornapply.sid
SID_CAPABILITIES = push
```

`SID_CAPABILITIES` says what the team may sign (Common.xcconfig): `none` (a free team, no entitlements), `push`
(Signing/Push.entitlements: send-tab pushes), `browser` (Signing/Browser.entitlements: push, the default browser and
passkeys, once Apple grants the entitlement). The app reads the same setting (`SidCapabilities`) and never offers what
its signature lacks. With automatic signing, Xcode registers the three bundle ids and turns on Push Notifications for
the app's id the first time it signs (it needs the team's account in Xcode > Settings > Accounts, or the App Store
Connect key given to `tools/archive.sh`).

## 3. The APNs key, for sent tabs (owner)

1. developer.apple.com > Certificates, Identifiers & Profiles > Keys > +: a name, tick **Apple Push Notifications
   service (APNs)**, Continue, Register, Download `AuthKey_<KEY ID>.p8`. Apple lets it be downloaded once. One key
   serves every app of the team, sandbox and production.
2. It is a secret. It goes to the sync server only: `SID_APNS_KEY_FILE` (the file, mounted read-only),
   `SID_APNS_KEY_ID`, `SID_APNS_TEAM_ID` (MKYG9C684S), `SID_APNS_TOPIC` (the bundle id) in the server's environment
   (`sid-server/docs/deploy.md` section 7). The sender is on sid-server's branch `feat/apns-sender`, not deployed.
3. Do not use `sid/secrets/AuthKey_*.p8` for this: that is an App Store Connect API key (notarization, and the other
   app "HIDEA AI" uses it too). Never revoke or rotate it.

## 4. The browser entitlement: default browser, and passkeys with it (owner, Account Holder)

Request it with Apple's form: https://developer.apple.com/contact/request/default-browser-entitlement/ (Apple's page:
https://developer.apple.com/documentation/xcode/preparing-your-app-to-be-the-default-browser). The same form offers
the app-installation entitlement (`com.apple.developer.browser.app-installation`, installing apps from the web where
the law allows it); Sid does not need it.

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
"macOS Browsers Passkeys") exists for macOS and Mac Catalyst only. For an iOS browser an Apple engineer wrote on the
developer forums that the default-browser entitlement is all it needs: WKWebView then answers WebAuthn (passkeys and
security keys) for any site. So there is nothing more to ask for the iPhone. Developers have also reported that on iOS
26.2 non-Safari browsers saw `isUserVerifyingPlatformAuthenticatorAvailable()` answer false; test on the iOS of the day.

When Apple grants it: the entitlement appears as a managed capability on the app's id (Identifiers > the app >
Additional Capabilities). Set `SID_CAPABILITIES = browser`. Some developers report that automatic signing does not
pick a managed capability up; then make the provisioning profile by hand on the portal. Check: Settings > Apps >
Default Apps > Browser App lists Sid; a passkey sign-in works on https://webauthn.io.

## 5. The App Store Connect record (owner)

Apps > + > New App: iOS; the name; primary language English (U.S.), add Korean; the bundle id; SKU `sid-ios`.

- **Category:** Utilities (browsers usually are; the app says `public.app-category.utilities`), Productivity second.
- **Age rating:** answer that the app gives unrestricted web access; Apple then gives it its highest age band.
- **Price:** free. **Availability:** as you like.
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

## 9. Archive, TestFlight, review (owner's go-ahead each time)

1. `apps/ios/tools/archive.sh` builds the device library, archives with the team and capabilities, and exports
   `target/ios/<version>-<build>/SID.ipa` for App Store Connect. Nothing is uploaded. Settings come from the
   environment: `SID_IOS_TEAM`, `SID_IOS_BUNDLE_ID`, `SID_IOS_CAPABILITIES` (push by default), and optionally an App
   Store Connect key (`ASC_KEY_PATH`, `ASC_KEY_ID`, `ASC_ISSUER_ID`) so that xcodebuild may register ids and make
   profiles without Xcode's sign-in. The first run makes the distribution profiles on Apple's side: the owner's step.
2. `apps/ios/tools/archive.sh --upload` sends the build to App Store Connect. After Apple's processing it shows in
   TestFlight: internal testers (the team) install it at once, external testers after a beta review.
3. Submit for review with the listing, the privacy answers and the notes above.

## 10. What the code already has for review

- Privacy manifests in all three bundles; required-reason APIs checked with `nm -u` on the built app (UserDefaults,
  the stat family, `fstatfs`/`fstatvfs`).
- Purpose strings for the camera, the microphone, speech, Face ID, location while in use, saving photos and the local
  network, in English and Korean.
- Background modes: fetch (sync and watched pages), audio (read aloud keeps reading), remote-notification (sent tabs).
- An account made in the app can be deleted in it.
- Pages are drawn by WebKit (guideline 2.5.6); no tracking, ads or analytics SDKs.
