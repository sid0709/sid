# Passwords and autofill

[← Guide](../README.md)

9 features. ✅ Yes · 🟡 Partial · 🧩 Extension · 🖼️ UI only · — No · ❔ Unknown

| Feature | Sid | sid-browser | Chrome | Edge | Safari | Firefox | Brave | Aside |
|---|---|---|---|---|---|---|---|---|
| [Offer to save and autofill passwords](#fill-save) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [View / edit / export saved passwords](#fill-manage) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Suggest strong passwords](#fill-generate) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Breach / weak password alerts](#fill-breach) | ✅ | 🟡 | ✅ | ✅ | ✅ | ✅ | ❔ | ❔ |
| [Create and use passkeys](#fill-passkeys) | 🟡 | ❔ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Store or autofill one-time codes](#fill-totp) | ✅ | 🟡 | — | — | ✅ | 🧩 | — | ✅ |
| [Address / contact autofill](#fill-address) | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 | ✅ | ✅ |
| [Payment card autofill](#fill-cards) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Works with 1Password/Bitwarden-style managers](#fill-third_party) | 🟡 | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| **Score** | **89** | **72** | **89** | **89** | **100** | **89** | **78** | **89** |

## Details

† marks a cell filled from background knowledge, not re-checked for this guide.

<a id="fill-save"></a>

### Offer to save and autofill passwords

`fill.save`

- **Sid** ✅ Yes: After an HTTPS page sends a sign-in, a bar under the toolbar offers Save, Update (same user, new password), Never for This Site or Not Now; when a sign-in field takes the keyboard, a bar suggests the site's saved sign-ins and fills the chosen one; also from the field's right-click Autofill…/⇧⌘J (HTTPS and same origin) (2026-12-04, compiled, not run) ([`crates/desktop/src/window/settings/private_data/fill_bar.rs`](../../../crates/desktop/src/window/settings/private_data/fill_bar.rs), [`crates/engine-cef/src/page_bridge.js`](../../../crates/engine-cef/src/page_bridge.js))
- **sid-browser** ✅ Yes: Login save prompt and autofill (own Keychain store) (`apps/macos/Sources/App/Profiles/LoginStore.swift:94@ff2938f8`, `apps/macos/Sources/App/Profiles/PasswordManager.swift:188@ff2938f8`)
- **Chrome** ✅ Yes: Google Password Manager offers to save and autofills; option for Touch ID confirmation on Mac †
- **Edge** ✅ Yes: Microsoft password manager saving and autofill †
- **Safari** ✅ Yes: Save and autofill with iCloud Keychain/Passwords app †
- **Firefox** ✅ Yes: Password save prompt and autofill †
- **Brave** ✅ Yes: Password saving and autofill †
- **Aside** ✅ Yes: Aside Vault saves, suggests and autofills logins (on by default) ([docs.aside.com](<https://docs.aside.com/help/passwords.md>))

<a id="fill-manage"></a>

### View / edit / export saved passwords

`fill.manage`

- **Sid** ✅ Yes: Settings > Autofill > Saved sign-ins: add, edit and delete logins; Copy Password (cleared from the clipboard after a minute) and Show, each after Touch ID or the Mac password; Export… to a CSV file (owner-only permissions) and Import… from the CSV of Chrome, Edge, Brave, Firefox, Safari, Bitwarden or 1Password (2026-12-04, compiled, not run) ([`crates/desktop/src/window/settings/private_data/passwords.rs`](../../../crates/desktop/src/window/settings/private_data/passwords.rs), [`crates/desktop/src/private_data/password_csv.rs`](../../../crates/desktop/src/private_data/password_csv.rs))
- **sid-browser** ✅ Yes: Passwords page: add, edit, delete, view, copy, CSV, agent access Ask/Allow/Never (`apps/views/ui/shell/passwords.js:247`)
- **Chrome** ✅ Yes: chrome://password-manager: view, edit, notes, import/CSV export †
- **Edge** ✅ Yes: Copy username, view password, and notes from the key icon panel in the address bar (154~156) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>))
- **Safari** ✅ Yes: View, edit, CSV export and shared groups in the Passwords app †
- **Firefox** ✅ Yes: Edit and export in about:logins; from 159 saved passwords are shown in the sidebar by default ([firefox.com](<https://www.firefox.com/en-US/firefox/159.0/releasenotes/>))
- **Brave** ✅ Yes: View, edit and export at brave://password-manager †
- **Aside** ✅ Yes: Settings > Passwords and the Vault screen: edit items, import, export, reset ([docs.aside.com](<https://docs.aside.com/help/passwords.md>))

<a id="fill-generate"></a>

### Suggest strong passwords

`fill.generate`

- **Sid** ✅ Yes: When a new password field takes the keyboard, the sign-in bar offers Use Strong Password: 20 characters from the system's secure random numbers, filled into the field and its repeat and saved at once with the form's user name (2026-12-04, compiled, not run) ([`crates/desktop/src/window/sign_in_bar.rs`](../../../crates/desktop/src/window/sign_in_bar.rs), [`crates/desktop/src/private_data/strong_password.rs`](../../../crates/desktop/src/private_data/strong_password.rs))
- **sid-browser** ✅ Yes: Suggests a strong password (20 characters) in sign-up fields (`crates/core/src/page_scripts.rs:48`, `apps/macos/Sources/App/Profiles/PasswordManager.swift:70@ff2938f8`)
- **Chrome** ✅ Yes: Automatically suggests strong passwords on sign-up forms †
- **Edge** ✅ Yes: Strong password suggestions †
- **Safari** ✅ Yes: Suggests a random 20-character strong password on sign-up and change forms ([appleworld.today](<https://appleworld.today/2026/10/how-to-use-automatic-password-strengthening-in-passwords-in-macos-27/>))
- **Firefox** ✅ Yes: Generates and saves a unique strong password per site ([firefox.com](<https://www.firefox.com/en-US/blog/free-firefox-cybersecurity-features/>))
- **Brave** ✅ Yes: Strong password suggestions †
- **Aside** ✅ Yes: Password generation shortcut, automatic saving of passwords generated at sign-up ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="fill-breach"></a>

### Breach / weak password alerts

`fill.breach`

- **Sid** ✅ Yes: Settings > Autofill marks weak and reused passwords, and Check for breached passwords looks them up in Have I Been Pwned (only the first five characters of each SHA-1 hash are sent, padded answers, through the profile's proxy); breached ones are marked until Sid quits. No automatic background check (2026-12-04, compiled, not run) ([`crates/desktop/src/private_data/breaches.rs`](../../../crates/desktop/src/private_data/breaches.rs), [`crates/desktop/src/private_data/password_health.rs`](../../../crates/desktop/src/private_data/password_health.rs))
- **sid-browser** 🟡 Partial: Reused and weak passwords are checked locally. Breach lookup is disabled because it needs a service (`crates/core/src/pages/passwords.rs:270`)
- **Chrome** ✅ Yes: Password checkup warnings (breached, weak, reused); automatic change offered on supported sites †
- **Edge** ✅ Yes: Password Monitor breach alerts and password health check †
- **Safari** ✅ Yes: Passwords > Security: flags weak, reused and leaked passwords, Change Password on Website ([appleworld.today](<https://appleworld.today/2026/10/how-to-use-automatic-password-strengthening-in-passwords-in-macos-27/>))
- **Firefox** ✅ Yes: Breached site password alerts (about:logins) †
- **Brave** ❔ Unknown: A feature replacing Google's leaked password check could not be confirmed †
- **Aside** ❔ Unknown: No mention of checking for leaked or weak passwords †

<a id="fill-passkeys"></a>

### Create and use passkeys

`fill.passkeys`

- **Sid** 🟡 Partial: Passkeys on a phone (scan the site's code) or a security key, through Chromium; since 1.34.0 (2026-12-11) the bundle has the Bluetooth purpose a phone passkey needs and Settings > Passwords has a Passkeys row. iCloud Keychain and Touch ID passkeys need the `com.apple.developer.web-browser.public-key-credential` entitlement, which Apple gives only to an organization account's Account Holder; team MKYG9C684S is an individual's, so it waits for the team's conversion. With `SID_PROVISIONING_PROFILE` the build embeds the entitlement, and since 1.34.2 it stops when the profile does not list the signing certificate (2026-12-11, built, not run) ([`docs/passkeys.md`](../../passkeys.md), [`packaging/macos/passkeys.py`](../../../packaging/macos/passkeys.py), [`crates/desktop/src/app/passkeys.rs`](../../../crates/desktop/src/app/passkeys.rs))
- **sid-browser** ❔ Unknown: No passkey UI or iCloud passkey entitlement. CEF default behavior such as security keys unverified † (`apps/macos/Config/App.entitlements@ff2938f8`)
- **Chrome** ✅ Yes: Google Password Manager passkeys (synced); macOS iCloud Keychain passkeys also usable †
- **Edge** ✅ Yes: Create and use passkeys, Microsoft password manager sync (enterprise sync 151) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: iCloud Keychain passkeys (Touch ID); third-party passkey providers can also be selected †
- **Firefox** ✅ Yes: Uses passkeys from the OS (macOS iCloud Keychain), security keys and third-party managers. No own store ([securityboulevard.com](<https://securityboulevard.com/2026/07/passkey-support-matrix-browser-os-and-feature-support/>))
- **Brave** ✅ Yes: Create and use passkeys (OS/device authenticator) †
- **Aside** ✅ Yes: Passkey storage and conditional sign-in, passkey import from Proton Pass, etc. ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="fill-totp"></a>

### Store or autofill one-time codes

`fill.totp`

- **Sid** ✅ Yes: A saved sign-in can keep the verification-code setup key a site gives (base32 or the otpauth:// address of its QR code; imported from Safari and Bitwarden CSV too). Sid makes the codes (TOTP, SHA-1/256/512, 6–8 digits): Copy Code in Settings > Autofill, and when a code field takes the keyboard the bar offers to fill it, both after Touch ID or the Mac password (2026-12-04, compiled, not run) ([`crates/desktop/src/private_data/totp.rs`](../../../crates/desktop/src/private_data/totp.rs))
- **sid-browser** 🟡 Partial: No TOTP storage. The agent reads verification email codes and links from connected Gmail (`crates/runner/src/mail.rs:164`)
- **Chrome** — No: No TOTP storage or autofill in the password manager. Gmail OTP autofill is a Canary flag experiment ([piunikaweb.com](<https://piunikaweb.com/2026/08/26/chrome-testing-gmail-otp-autofill/>))
- **Edge** — No: No TOTP autofill in the password manager (separate authenticator app) †
- **Safari** ✅ Yes: Register verification codes in the Passwords app, then autofill in Safari †
- **Firefox** 🧩 Extension: No own verification code storage. Third-party password manager extensions †
- **Brave** — No: No TOTP storage or autofill †
- **Aside** ✅ Yes: Scan and save 2FA QR. The agent enters codes without seeing the secret ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="fill-address"></a>

### Address / contact autofill

`fill.address`

- **Sid** ✅ Yes: When an address field of an HTTPS page takes the keyboard, a bar under the toolbar suggests up to three saved addresses and fills the chosen one into that form; all of them from the field's right-click Autofill…/⇧⌘J. The page reports only the kind of field (2026-12-04, compiled, not run) ([`crates/desktop/src/window/settings/private_data/fill_bar.rs`](../../../crates/desktop/src/window/settings/private_data/fill_bar.rs), [`crates/engine-cef/src/page_bridge.js`](../../../crates/engine-cef/src/page_bridge.js))
- **sid-browser** ✅ Yes: Address saving and autofill (`apps/macos/Sources/App/Profiles/Autofill.swift:129@ff2938f8`)
- **Chrome** ✅ Yes: Addresses + enhanced autofill (passport, driver's license, vehicle), 2026-06 integration with Google Wallet ID information ([9to5google.com](<https://9to5google.com/2026/06/23/chrome-autofill-google-wallet-2/>))
- **Edge** ✅ Yes: Addresses + Enhanced Autofill: special forms such as passport and driver's license (148/156) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>))
- **Safari** ✅ Yes: AutoFill: name, address and phone from the contact card †
- **Firefox** 🟡 Partial: Address autofill rolling out gradually by country (2026: CH, AU, IN, IT, PL, AT, NL etc.); Korea not confirmed ([firefox.com](<https://www.firefox.com/en-US/firefox/149.0/releasenotes/>))
- **Brave** ✅ Yes: Address autofill †
- **Aside** ✅ Yes: Autofill and saving of identity (billing information) fields ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="fill-cards"></a>

### Payment card autofill

`fill.cards`

- **Sid** ✅ Yes: When a card field of an HTTPS page takes the keyboard, a bar under the toolbar suggests saved cards and fills the chosen one after Touch ID or the Mac password; also from the field's right-click Autofill…/⇧⌘J (2026-12-04, compiled, not run) ([`crates/desktop/src/window/settings/private_data/fill_bar.rs`](../../../crates/desktop/src/window/settings/private_data/fill_bar.rs), [`crates/engine-cef/src/page_bridge.js`](../../../crates/engine-cef/src/page_bridge.js))
- **sid-browser** ✅ Yes: Card saving and autofill (`apps/macos/Sources/App/Profiles/Autofill.swift:217@ff2938f8`)
- **Chrome** ✅ Yes: Google Pay/local card saving and autofill, CVC or biometric verification on use †
- **Edge** ✅ Yes: Card autofill is under Settings > Passwords and autofill. Wallet and Express checkout were retired ([support.microsoft.com](<https://support.microsoft.com/en-us/edge/wallet-is-retired-in-microsoft-edge>))
- **Safari** ✅ Yes: AutoFill credit cards + Apple Pay †
- **Firefox** ✅ Yes: Card autofill (all regions from 135); CVV saving and filling from 161 (gradual) ([firefox.com](<https://www.firefox.com/en-US/firefox/161.0/releasenotes/>))
- **Brave** ✅ Yes: Card autofill †
- **Aside** ✅ Yes: Card autofill and saving in payment iframes. Clipboard cleared after copying a card number ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="fill-third_party"></a>

### Works with 1Password/Bitwarden-style managers

`fill.third_party`

- **Sid** 🟡 Partial: Built, not run: with pages in Chrome's runtime style (the default on macOS and Windows) Web Store extensions work in normal tabs, with content scripts, service workers, messaging, shortcuts and an extension's inline autofill. For a manager's desktop app (Bitwarden, 1Password) Sid copies the native-messaging host manifests that Chrome, Chromium, Edge, Brave and Vivaldi installed into its own folder, naming the extensions allowed to use each program. A desktop app that checks the browser's signature (1Password) may refuse an unsigned Sid; Windows (registry) and Linux hosts are not mirrored; passkey providers are not addressed (2026-12-06) ([`crates/engine-cef/src/extensions/native_messaging.rs`](../../../crates/engine-cef/src/extensions/native_messaging.rs), [`progress/chrome-runtime.md`](../progress/chrome-runtime.md), [`docs/chrome-runtime.md`](../../chrome-runtime.md))
- **sid-browser** 🟡 Partial: 1Password etc. via Chrome extensions (own engine) and native messaging. Not actually verified (`engine/README.md:59`)
- **Chrome** ✅ Yes: Supports extensions such as 1Password and Bitwarden, passkey provider extensions possible †
- **Edge** ✅ Yes: Extensions such as 1Password and Bitwarden can be used †
- **Safari** ✅ Yes: 1Password, Bitwarden etc.: Safari extension + macOS AutoFill provider †
- **Firefox** ✅ Yes: Supports extensions such as 1Password and Bitwarden †
- **Brave** ✅ Yes: Supports extensions such as 1Password and Bitwarden †
- **Aside** ✅ Yes: Integration/import for 1Password, Bitwarden, Apple Passwords, NordPass. 1Password requires manual setup ([docs.aside.com](<https://docs.aside.com/help/troubleshooting.md>))
