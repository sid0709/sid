# Passkeys on the Mac

How passkeys work in Sid for macOS, what Apple has to grant first, and what to do once it has.

## What works in every build

Sid's engine is Chromium (CEF, Chrome style), so a site's passkey request shows Chromium's own sheet. Without Apple's
entitlement that sheet offers:

- **a phone or tablet**: the QR code, then Bluetooth to reach the phone (the "hybrid" passkey). Since 1.33.0 the app
  carries `NSBluetoothAlwaysUsageDescription` (`packaging/macos/voice_privacy.py`); without it macOS would stop Sid the
  moment Chromium looks for the phone.
- **a security key** (USB or NFC).

Not available yet: passkeys kept in iCloud Keychain (the Passwords app), which is what Safari offers first.
Settings > Passwords and autofill says which of the two a build has.

## What the entitlement turns on

Chromium asks the system, at run time, whether the process holds
`com.apple.developer.web-browser.public-key-credential` (`device/fido/mac/icloud_keychain_sys.mm`,
`ProcessHasEntitlement`). With it, on macOS 13.5 or later, the sheet offers iCloud Keychain passkeys, to make and to
sign in with, through `ASAuthorizationWebBrowserPublicKeyCredentialManager`. Sid needs no code of its own for this.

Chrome's own Touch ID profile passkeys are another matter: their keychain access group is compiled into the engine
(`MAC_TEAM_IDENTIFIER_STRING "." MAC_BUNDLE_IDENTIFIER_STRING ".webauthn"`, `chrome_web_authentication_delegate.cc`)
and they need the `keychain-access-groups` entitlement as well. That takes an engine patch and rebuild; it is not
part of this.

## The request to file with Apple

The entitlement is restricted. Apple grants it to a team on request, through its own form.

- **Who files it:** the Account Holder of the Apple Developer team that signs Sid (team `MKYG9C684S`). Developers on
  Apple's forums report that other roles get "Your account can't access this page" on the form. That is a forum
  report, not something Apple's pages say.
- **Where:** Apple's documentation page for the entitlement links the form, "Request the macOS Web Browser Public Key
  Credential Entitlement":
  <https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.web-browser.public-key-credential>
  The iPhone session reported the form's own address as
  <https://developer.apple.com/contact/request/macos-browsers-passkeys/> (12-11; not opened from here).
- **First:** register the App ID if it is not there yet: Certificates, Identifiers & Profiles > Identifiers > + > App
  IDs > App, platform macOS, Bundle ID **explicit** `org.sid.browser`, description "Sid".
- **Not before about 2026-12-18 01:25 UTC:** the free personal team `K4P3LXTCJ6` holds `org.sid.browser` (and its
  `.share` and `.widgets`), which Xcode registered when it signed the iPhone's development builds, so team
  `MKYG9C684S` is told the id is not available until that hold ends. It is expected to end when the free team's last
  profile for it expires, and every further free-team build renews it (`docs/ios-app-store.md`, section 1). The owner
  decided on 12-11 that the iPhone app ships from `MKYG9C684S` as `org.sid.browser` too, so one registration by the
  Account Holder then serves both the Mac passkey entitlement and the iPhone app.

What to answer:

| Field | Answer |
|---|---|
| App name | Sid |
| Bundle ID | `org.sid.browser` |
| Platform | macOS |
| Is the app a web browser? | Yes |
| Distribution | Outside the Mac App Store: Developer ID signed and notarized, <https://github.com/sid0709/sid-releases> |

For the free text, this describes it:

> Sid is a web browser for macOS built on Chromium (CEF). It loads any website the person enters in its address bar,
> handles http and https links as a browser the person can make their default, and is signed with our Developer ID and
> notarized. We ask for the Web Browser Public Key Credential entitlement so that websites the person visits can create
> and use passkeys in iCloud Keychain, on the person's behalf and with the system's own prompt, through
> ASAuthorizationWebBrowserPublicKeyCredentialManager, as Chrome and Firefox do on macOS. Today Sid can offer only
> passkeys on a phone or a security key.

Apple's forums also report requests that stayed "Submitted" for weeks, and one granted by email that the portal still
showed as Submitted; Developer Support sorted those out.

## Once Apple has granted it

1. Identifiers > `org.sid.browser`: the capability **Web Browser Public Key Credential Requests** shows as enabled.
2. Profiles > + > Distribution > **Developer ID**; App ID `org.sid.browser`; the Developer ID Application
   certificate Sid is signed with; name it "Sid Developer ID". Download it (`.provisionprofile`).
3. Keep it out of the repository, for example `~/keys/Sid_Developer_ID.provisionprofile`, and set
   `SID_PROVISIONING_PROFILE` to its path in the runner's `.env` (`docs/release-runner.md`) or the shell.
4. `python3 packaging/release.py check` says `passkeys: iCloud Keychain on, with Sid Developer ID ...`.
   `build` copies the profile to `SID.app/Contents/embedded.provisionprofile` and signs the app with the entitlement
   (and `com.apple.application-identifier`, `com.apple.developer.team-identifier`, as the profile says); the helpers
   get nothing new. `verify` checks the signed app carries both.
5. By hand: open webauthn.io, choose Register, and see the system's iCloud Keychain sheet; Settings > Passwords and
   autofill says "iCloud Keychain".

## Without a profile

Nothing changes: the restricted entitlement is never added without a profile that grants it, because macOS stops an
app that claims one without such a profile as it starts. A profile that is set but cannot serve (another team, another
App ID, no passkey entitlement, expired) stops the build with the reason; CI's lenient mode (`SID_SIGNING_LENIENT=1`)
warns and builds without it. `packaging/tests/test_macos_passkeys.py` covers these.
