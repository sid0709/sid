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

- **Who files it:** Apple's page for the entitlement (opened 12-11) says the request is made by the Account Holder of
  an **organization's** Apple Developer account. Team `MKYG9C684S` signs as a person ("Developer ID Application: Thomas
  Fowler"), which is what an Individual membership's certificate says, so as it stands it cannot ask. It first needs
  an Organization membership: a legal entity with a D-U-N-S number, enrolled as an organization, or the Individual
  membership converted through Apple Developer Program Support. Its certificates then carry the organization's name.
  Until then Sid stays at a phone or a security key for passkeys. (The iPhone's default-browser entitlement has no
  such condition, `docs/ios-app-store.md`.) The owner decided on 12-11 to pursue the Organization membership: see
  [Becoming an organization](#becoming-an-organization) below.
- **Apple's criteria, which Sid meets:** the app lists the `http` and `https` schemes in its Info.plist
  (`packaging/macos/bundle.py`, `CFBundleURLTypes`); at launch it offers a field to enter an address (the address bar
  and the start page's box); and it goes straight to an address it is given and draws the page there. A Safe Browsing
  warning for a dangerous page is allowed.
- **Where:** Apple's documentation page for the entitlement links the request form, "macOS Browsers Passkeys":
  <https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.web-browser.public-key-credential>
  (the iPhone session reported the form itself at
  <https://developer.apple.com/contact/request/macos-browsers-passkeys/>). Apple reviews each request against its
  criteria and, once it accepts one, adds the entitlement to the account as a managed capability.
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

## Becoming an organization

The passkey request needs an organization's Account Holder, so team `MKYG9C684S` has to become an organization team
first. The owner decided on 12-11 to pursue that. None of it is code: it is the company's paperwork and the Account
Holder's requests to Apple.

### Which way

- **Convert `MKYG9C684S` (the way to aim for).** Apple's page "Updating your account information" sends this to the
  form "Migrate individual account" (<https://developer.apple.com/contact/request/migrate-individual-account>). The
  team's Account Holder files it, must be the **founder or a cofounder** of the organization, and gives its D-U-N-S
  Number; Apple may ask for business documents. Apple Developer Support answered on its forums (thread 853310,
  October 2026) that the Team ID stays the same. With the same team, nothing changes for people who already use Sid:
  for a Developer ID app macOS ties the keychain items and the permissions people granted (camera, microphone, screen)
  to the team in the signature's designated requirement, not to the certificate's name. The notary key (`sid-notary`)
  and the App ID `org.sid.browser` with the iPhone app stay where they are. Apple's DTS doubts the change can be undone
  (thread 836000): treat it as one way.
- **If the Account Holder is not a founder of the company:** ask Apple first to move the Account Holder role to one who
  is (Apple does that for individual teams only case by case), or take the second way.
- **Or enroll the company as a new team.** A new Team ID, so: a new Developer ID certificate and notary key; on the
  first update signed by the new team macOS asks again for the permissions people gave Sid and may ask about its
  keychain item; the iPhone app and `org.sid.browser` have to move to the new team (Apple's App Transfer once the app
  is on the App Store, Developer Support before that). Sid's updater keeps working: it checks the update is validly
  signed with the right bundle id and version (`crates/desktop/src/update/install.rs`, `verify_root`) and does not pin
  a team.

### What the company needs (either way)

From Apple's enrollment and D-U-N-S pages:

- **A legal entity**: a corporation (in Korea a 주식회사 or 유한회사), a partnership or an LLC. A sole proprietorship
  (개인사업자) is not one: Apple enrolls it as an individual, so it does not help here.
- **A D-U-N-S Number registered to that legal entity**: look it up with Apple's tool, or ask D&B for one through it
  (free). Allow up to 5 business days for D&B and then up to 2 more before Apple sees it.
- **A public, working website on the company's domain**, and a work email address on that domain.
- **Authority**: for a conversion, the founder or a cofounder; for a new enrollment, someone who can bind the company to
  agreements (others need a reference who can confirm it).
- **Business documents**, possibly notarized copies, if Apple asks.

### When to file

- A team reported on Apple's forums (thread 840600, August 2026) that while its conversion was pending it could not
  upload new builds or distribute, for weeks. So file right after a Mac release, with the iPhone submission either
  done or ready to wait, and plan no release until Apple has finished.
- Never revoke the current Developer ID certificate, and keep its backup (`secrets/Certificates_Sid.p12`): Apple says
  an app signed with a revoked Developer ID certificate can no longer be installed or opened.

### What to write in the conversion form

A draft for the Account Holder to adapt:

> We would like to convert our individual Apple Developer Program membership (Team ID MKYG9C684S) to an organization
> membership for [legal entity name], D-U-N-S Number [number], which I [founded / cofounded]. Before the change,
> please confirm in writing: (1) that the Team ID MKYG9C684S stays the same; (2) that our current Developer ID
> Application certificate stays valid and is not revoked, so the notarized builds people already have keep opening;
> (3) whether notarization and App Store Connect uploads keep working while the request is reviewed. Once the team is
> an organization we will request the macOS Browsers Passkeys entitlement for our browser, Sid (org.sid.browser).

### After Apple has converted the team

1. The membership page says Organization, with the company's legal name. If the App Store's seller name still shows
   the person's name, ask Developer Support (forum thread 813734 reports it does not always follow by itself).
2. Make a Developer ID Application certificate in the organization's name (Certificates > + > Developer ID; Account
   Holder only), so Gatekeeper names the company. Import it on the release Mac and set `SID_SIGN_IDENTITY` in the
   runner's `.env` to its name or SHA-1. The old certificate stays valid until it expires: leave it.
3. File the passkey request above as the organization's Account Holder.
4. Make the provisioning profile with the **new** certificate selected ("Once Apple has granted it" below). A profile
   lists the certificates that may sign the app, and macOS refuses to open an app whose profile does not list its
   certificate; since 1.34.2 `release.py check` and the build stop when the two do not match.

## Once Apple has granted it

1. Identifiers > `org.sid.browser`: the capability **Web Browser Public Key Credential Requests** shows as enabled.
2. Profiles > + > Distribution > **Developer ID**; App ID `org.sid.browser`; the Developer ID Application
   certificate Sid is signed with; name it "Sid Developer ID". Download it (`.provisionprofile`). After a new
   certificate, make the profile again with it.
3. Keep it out of the repository, for example `~/keys/Sid_Developer_ID.provisionprofile`, and set
   `SID_PROVISIONING_PROFILE` to its path in the runner's `.env` (`docs/release-runner.md`) or the shell.
4. `python3 packaging/release.py check` says `passkeys: iCloud Keychain on, with Sid Developer ID ...`, and stops if the
   profile does not list the certificate of `SID_SIGN_IDENTITY`.
   `build` copies the profile to `SID.app/Contents/embedded.provisionprofile` and signs the app with the entitlement
   (and `com.apple.application-identifier`, `com.apple.developer.team-identifier`, as the profile says); the helpers
   get nothing new. The build's own check stops if the certificate the app was signed with is not one the profile
   lists. `verify` checks the signed app carries both.
5. By hand: open webauthn.io, choose Register, and see the system's iCloud Keychain sheet; Settings > Passwords and
   autofill says "iCloud Keychain".

## Without a profile

Nothing changes: the restricted entitlement is never added without a profile that grants it, because macOS stops an
app that claims one without such a profile as it starts. A profile that is set but cannot serve (another team, another
App ID, no passkey entitlement, expired, made with another certificate) stops the build with the reason; CI's lenient mode (`SID_SIGNING_LENIENT=1`)
warns and builds without it. `packaging/tests/test_macos_passkeys.py` covers these.
