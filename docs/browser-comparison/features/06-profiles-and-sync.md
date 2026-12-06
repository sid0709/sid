# Profiles and sync

[← Guide](../README.md)

10 features. ✅ Yes · 🟡 Partial · 🧩 Extension · 🖼️ UI only · — No · ❔ Unknown

| Feature | Sid | sid-browser | Chrome | Edge | Safari | Firefox | Brave | Aside |
|---|---|---|---|---|---|---|---|---|
| [Multiple profiles](#sync-profiles) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Profile picker at startup / manage profiles](#sync-picker) | ✅ | ✅ | ✅ | 🟡 | 🟡 | ✅ | ✅ | ✅ |
| [Private browsing window](#sync-private) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Guest mode](#sync-guest) | ✅ | ✅ | ✅ | ✅ | — | — | ✅ | ❔ |
| [Sync bookmarks, history, tabs, passwords across devices](#sync-account) | 🟡 | 🖼️ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Sync end-to-end encrypted by default or by option](#sync-e2ee) | 🟡 | 🖼️ | 🟡 | ❔ | ✅ | ✅ | ✅ | 🟡 |
| [Send a tab or file to another device](#sync-send_tab) | 🟡 | — | ✅ | ✅ | 🟡 | ✅ | ❔ | ❔ |
| [Import data from other browsers](#sync-import) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Export bookmarks/passwords/data](#sync-export) | ✅ | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Back up or move a whole profile](#sync-profile_transfer) | 🟡 | — | — | — | 🟡 | ✅ | — | — |
| **Score** | **80** | **55** | **85** | **75** | **75** | **90** | **80** | **65** |

## Details

† marks a cell filled from background knowledge, not re-checked for this guide.

<a id="sync-profiles"></a>

### Multiple profiles

`sync.profiles`

- **Sid** ✅ Yes: Multiple profiles (name and color), toolbar profile menu ([`crates/desktop/src/chrome/popup/toolbar/profile.rs:42`](../../../crates/desktop/src/chrome/popup/toolbar/profile.rs#L42))
- **sid-browser** ✅ Yes: Per-profile data and windows, Profiles menu (`apps/macos/Sources/App/App/SidBrowserApp.swift:337@ff2938f8`)
- **Chrome** ✅ Yes: Complete separation of data, extensions, and theme color per profile †
- **Edge** ✅ Yes: Multiple profiles + automatic work/personal profile switching †
- **Safari** ✅ Yes: Profiles: separate history, cookies, extensions, Tab Groups and favorites (passwords shared), synced across devices ([support.apple.com](<https://support.apple.com/en-au/105100>))
- **Firefox** ✅ Yes: New profile management (fully available from 150): per-profile data separation, avatar, theme ([firefox.com](<https://www.firefox.com/en-US/firefox/150.0/releasenotes/>))
- **Brave** ✅ Yes: Multiple profiles †
- **Aside** ✅ Yes: Profiles v2: multiple profiles in one account, name, color, icon, one-time seeding from another profile ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="sync-picker"></a>

### Profile picker at startup / manage profiles

`sync.picker`

- **Sid** ✅ Yes: Profile picker window at startup; add, edit (name, color, ad blocking, proxy) and delete (data remains on disk) ([`crates/desktop/src/profile_picker.rs:21`](../../../crates/desktop/src/profile_picker.rs#L21))
- **sid-browser** ✅ Yes: Picker window at startup when there are 2 or more profiles (`apps/macos/Sources/App/App/SidBrowserApp.swift:61@ff2938f8`)
- **Chrome** ✅ Yes: Profile picker screen at startup (showing it is optional), add and delete profiles †
- **Edge** 🟡 Partial: Switch and manage from the profile icon menu or settings. A picker screen at startup is not the default †
- **Safari** 🟡 Partial: No startup chooser screen. Pick a profile in File > New Window; per-site Open Links With Profile ([support.apple.com](<https://support.apple.com/en-au/105100>))
- **Firefox** ✅ Yes: Profile chooser window and profile menu, about:profiles †
- **Brave** ✅ Yes: Profile picker screen at startup †
- **Aside** ✅ Yes: In-window profile switcher and profile menu. A new profile is created locally right away ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="sync-private"></a>

### Private browsing window

`sync.private`

- **Sid** ✅ Yes: ⇧⌘N private window (stored in memory, third-party cookies blocked, AI hidden). Reads the profile's bookmarks and history, follows its proxy, and can use its own search engine (Settings > Search) ([`crates/engine-cef/src/runtime/startup.rs:154`](../../../crates/engine-cef/src/runtime/startup.rs#L154))
- **sid-browser** ✅ Yes: Private window (New Incognito Window) (`apps/macos/Sources/App/App/SidBrowserApp.swift:138@ff2938f8`)
- **Chrome** ✅ Yes: ⌘⇧N Incognito window. Third-party cookies blocked by default †
- **Edge** ✅ Yes: InPrivate (⌘⇧N). From 153, same tracking prevention level as normal windows ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Private window (⇧⌘N): advanced tracking and fingerprinting protection by default, Touch ID lock ([support.apple.com](<https://support.apple.com/guide/safari/browse-privately-ibrw1069/27.0/mac/27>))
- **Firefox** ✅ Yes: Private window (⇧⌘P); End Private Session (flame) button from 151 ([firefox.com](<https://www.firefox.com/en-US/firefox/151.0/releasenotes/>))
- **Brave** ✅ Yes: Private window (inherits site permissions more strictly since 1.98) + Tor window ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ✅ Yes: Incognito. The agent's Incognito tasks run without login state or Vault ([aside.com](<https://aside.com/blog/ai-agent-that-doesnt-get-blocked>))

<a id="sync-guest"></a>

### Guest mode

`sync.guest`

- **Sid** ✅ Yes: Guest from the profile menu (stored in memory; network settings follow the Default profile) ([`crates/engine-cef/src/runtime/startup.rs:149`](../../../crates/engine-cef/src/runtime/startup.rs#L149))
- **sid-browser** ✅ Yes: Guest window in the Profiles menu (`apps/macos/Sources/App/App/SidBrowserApp.swift:337@ff2938f8`)
- **Chrome** ✅ Yes: Profile menu > Guest window (no traces saved) †
- **Edge** ✅ Yes: Browse as guest †
- **Safari** — No: No guest mode (substitute: macOS guest user account) †
- **Firefox** — No: No guest mode †
- **Brave** ✅ Yes: Guest window †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="sync-account"></a>

### Sync bookmarks, history, tabs, passwords across devices

`sync.account`

- **Sid** 🟡 Partial: Account sync is built and not run: the `account` library (sign-up with a recovery key, sessions, devices, last-writer-wins records with tombstones, an event stream) and the `sid-server` service were written and tested together (64 library tests, 23 end-to-end tests), and the owner's agent is wiring the desktop side (Settings > Account, a background worker, keys in the OS keychain, adapters for bookmarks, history, passwords, addresses, settings, tabs, extensions and the reading list: WP1 and WP2, partial, still being integrated on 2026-12-06). No server runs anywhere yet. Manual WebDAV (HTTPS) Merge & sync of bookmarks, history, reading list and shortcuts exists ([`crates/account/`](../../../crates/account/), [`crates/desktop/src/app/account.rs`](../../../crates/desktop/src/app/account.rs), [`crates/desktop/src/profile_transfer/remote.rs:9`](../../../crates/desktop/src/profile_transfer/remote.rs#L9), [`progress/sync.md`](../progress/sync.md), [`progress/server-wiring.md`](../progress/server-wiring.md))
- **sid-browser** 🖼️ UI only: E2EE sync client and UI exist but do not work because the service URL is empty. No server code (`apps/macos/Config/Info.plist:100`, `crates/core/src/sync/service.rs:109`)
- **Chrome** ✅ Yes: Google Account: bookmarks, history, tabs, passwords, payments, settings, saved tab groups †
- **Edge** ✅ Yes: Sync of favorites, passwords, history, tabs, and Workspaces. Sign-in with Google (150~) and Apple (157) accounts also added ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: iCloud with Apple Account: bookmarks, history, tabs, Tab Groups, profiles, extensions, passwords ([support.apple.com](<https://support.apple.com/en-us/102651>))
- **Firefox** ✅ Yes: Mozilla account Sync: bookmarks, history, open tabs, passwords, add-ons, settings †
- **Brave** ✅ Yes: Brave Sync: syncs bookmarks, history, passwords, tabs, etc. with a sync code/QR, no account †
- **Aside** ✅ Yes: Syncs bookmarks, history, tab groups, pinned tabs, some cookies and Vault. Open tabs on other devices are not visible ([docs.aside.com](<https://docs.aside.com/help/devices.md>))

<a id="sync-e2ee"></a>

### Sync end-to-end encrypted by default or by option

`sync.e2ee`

- **Sid** 🟡 Partial: Manual WebDAV sync encrypts before upload with AES-256-GCM (PBKDF2 600k) and a passphrase of 12+ characters ([`crates/desktop/src/profile_transfer.rs:19`](../../../crates/desktop/src/profile_transfer.rs#L19)). Account sync (built, not run) is always end-to-end encrypted with no passphrase to choose: Argon2id (64 MiB, 3 passes) from the password gives the keys, a random account key encrypts every record with XChaCha20-Poly1305 bound to the account, collection, record and time, and the server holds ciphertext only (known-answer tests in the library); a recovery key is shown once and a lost password with a lost recovery key means lost data. The recovery-key screen and the app wiring are WP1 of the owner's agent, partial, not run ([`crates/account/src/crypto/`](../../../crates/account/src/crypto/), [`progress/sync.md`](../progress/sync.md))
- **sid-browser** 🖼️ UI only: Passphrase-based end-to-end encryption design (encrypted on device). Disabled for lack of a service (`crates/core/src/sync/engine.rs:7`)
- **Chrome** 🟡 Partial: Turning on a 'sync passphrase' gives E2EE (some features limited). Not the default †
- **Edge** ❔ Unknown: Could not confirm an E2EE option for full sync (no user sync passphrase) †
- **Safari** ✅ Yes: History, iCloud tabs, Tab Groups and passwords are E2EE by default. Bookmarks are E2EE only with Advanced Data Protection on ([support.apple.com](<https://support.apple.com/en-us/102651>))
- **Firefox** ✅ Yes: Sync data is end-to-end encrypted by default †
- **Brave** ✅ Yes: Synced data is end-to-end encrypted based on the sync code †
- **Aside** 🟡 Partial: Vault syncs after encryption and needs a recovery key. The general sync key is 'kept by Aside for the account' ([docs.aside.com](<https://docs.aside.com/help/devices.md>))

<a id="sync-send_tab"></a>

### Send a tab or file to another device

`sync.send_tab`

- **Sid** 🟡 Partial: Built, not run: `Account::send_tab`, `poll_inbox` and `ack_tab` seal a page address in a box for the target device (X25519, HKDF, XChaCha20-Poly1305) that the server cannot read or forge, with a 7-day inbox, event-stream or long-poll delivery; only pages (`http` and `https`) are sent, not files. The menu items, the list of received tabs and the notification are WP3 of the owner's agent (partial, not run, still being integrated on 2026-12-06); the APNs and FCM push senders are stubs and the mobile screens are not built ([`crates/account/src/sendtab.rs`](../../../crates/account/src/sendtab.rs), [`crates/desktop/src/app/account/send_tabs.rs`](../../../crates/desktop/src/app/account/send_tabs.rs), [`progress/sync.md`](../progress/sync.md), [`progress/server-wiring.md`](../progress/server-wiring.md))
- **sid-browser** — No: No send tab to device. Only sync's Open tabs (not working) (`apps/macos/Sources/App/Sync/SyncSettings.swift:3@ff2938f8`)
- **Chrome** ✅ Yes: Send to your devices. From 2026-09, also carries over scroll position and in-progress forms (157 adds a right-click shortcut) ([androidauthority.com](<https://www.androidauthority.com/google-chrome-gemini-quizzes-cross-device-tab-sharing-3714859/>))
- **Edge** ✅ Yes: Send tabs with 'Send tab to devices' (a fix was reported after a 2026-01 v144 bug). Drop, for files and notes, was retired in 152 ([learn.microsoft.com](<https://learn.microsoft.com/en-au/answers/questions/5703169/send-tab-to-devices-not-working>))
- **Safari** 🟡 Partial: Rather than a dedicated 'send tab', continue via Share > AirDrop, Handoff or iCloud Tabs †
- **Firefox** ✅ Yes: Send Tab to Device; from 152 a Send tab button can be added to the toolbar ([firefox.com](<https://www.firefox.com/en-US/firefox/152.0/releasenotes/>))
- **Brave** ❔ Unknown: 'Send to device' was not checked this time †
- **Aside** ❔ Unknown: Open tabs on other computers are not visible. No mention of a send feature ([docs.aside.com](<https://docs.aside.com/help/devices.md>))

<a id="sync-import"></a>

### Import data from other browsers

`sync.import`

- **Sid** ✅ Yes: Bookmarks and history (latest 1000) from Chrome, Edge, Safari and Firefox profiles, and from Brave, Arc, Dia, Vivaldi, Chromium and Opera on macOS, Windows and Linux wherever each is installed (Arc for Windows is a Store package). Arc's Favorites and each space's pinned tabs are read from its `StorableSidebar.json`, leniently, and arrive as folders. Also Netscape HTML bookmark files, and passwords from the CSV export of any browser or password manager (Settings > Autofill > Import passwords). Databases are read from a copy, so the other browser can stay open. No cookies. The Arc and Dia locations and Arc's file layout come from public descriptions, not an install, so they are unchecked; the Arc reader was tested on a made-up sample (2026-12-04 and 2026-12-06, compiled, not run) ([`crates/desktop/src/profile_picker/import/sources.rs`](../../../crates/desktop/src/profile_picker/import/sources.rs), [`crates/desktop/src/profile_picker/import/sources/arc.rs`](../../../crates/desktop/src/profile_picker/import/sources/arc.rs), [`crates/desktop/src/private_data/password_csv.rs`](../../../crates/desktop/src/private_data/password_csv.rs))
- **sid-browser** ✅ Yes: All Chrome profiles (bookmarks, history, cookies, passwords, extensions, tabs, search engines, addresses, cards), parts of Safari (`crates/core/src/import/chrome.rs`, `crates/core/src/import/job.rs`)
- **Chrome** ✅ Yes: Import bookmarks, passwords, and history from Safari, Firefox, or HTML files in settings †
- **Edge** ✅ Yes: Import from Chrome, Safari, and Firefox; from 158, Google Account data in settings (Windows) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>))
- **Safari** ✅ Yes: File > Import Browsing Data from File or Folder (bookmarks, history, extensions, cards, passwords) ([support.apple.com](<https://support.apple.com/guide/safari/ibrw9ffa6d10/mac>))
- **Firefox** ✅ Yes: Import from Chrome, Safari etc. (161: also reflects Chrome visit frequency) ([firefox.com](<https://www.firefox.com/en-US/firefox/161.0/releasenotes/>))
- **Brave** ✅ Yes: Import from Chrome, Safari, Firefox, etc. †
- **Aside** ✅ Yes: Chrome, Edge, Safari, Arc, Dia, Atlas, Comet, Firefox, Helium. Multiple profiles at once ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="sync-export"></a>

### Export bookmarks/passwords/data

`sync.export`

- **Sid** ✅ Yes: Encrypted file export of the library (bookmarks, history, reading list, shortcuts) and, in format 2, also the profile's settings and keyboard shortcuts; cookies, saved passwords, cards, addresses and the Vault are left out of it. Bookmarks as an HTML file, and saved passwords as a CSV file after Touch ID or the Mac password (2026-12-04 and 2026-12-06, compiled, not run) ([`crates/desktop/src/window/settings/transfer.rs:7`](../../../crates/desktop/src/window/settings/transfer.rs#L7), [`crates/browser-core/src/profile/transfer/settings.rs`](../../../crates/browser-core/src/profile/transfer/settings.rs), [`crates/desktop/src/window/settings/private_data/passwords.rs`](../../../crates/desktop/src/window/settings/private_data/passwords.rs), [`crates/desktop/src/private_data/password_csv.rs`](../../../crates/desktop/src/private_data/password_csv.rs))
- **sid-browser** 🟡 Partial: Only about password CSV export. No bookmark or full data export (`apps/views/ui/shell/passwords.js:42`)
- **Chrome** ✅ Yes: Bookmarks HTML, passwords CSV, Google Takeout †
- **Edge** ✅ Yes: Export favorites HTML and passwords CSV †
- **Safari** ✅ Yes: File > Export Browsing Data to File (.zip, caution: plaintext data) ([support.apple.com](<https://support.apple.com/en-za/guide/safari/ibrwebf10132/mac>))
- **Firefox** ✅ Yes: Export bookmarks as HTML/JSON, passwords as CSV †
- **Brave** ✅ Yes: Export bookmarks and passwords †
- **Aside** ✅ Yes: Vault export supported. No export backup of chat or task history ([docs.aside.com](<https://docs.aside.com/help/passwords.md>))

<a id="sync-profile_transfer"></a>

### Back up or move a whole profile

`sync.profile_transfer`

- **Sid** 🟡 Partial: An exported encrypted copy (format 2: AES-256-GCM and PBKDF2; a newer format is refused) carries the library (bookmarks, history, reading list and shortcuts) and also the profile's settings, meaning preferences, site rules, search engine, start page, toolbar and downloads, and its keyboard shortcuts. Import asks Merge or Replace, and Replace confirms with the counts. Cookies, saved passwords, cards, addresses and the Vault are left out, and the screen says why. WebDAV syncs keep the older format, which holds the library only (2026-12-06, compiled, not run) ([`crates/browser-core/src/profile/transfer/settings.rs`](../../../crates/browser-core/src/profile/transfer/settings.rs), [`crates/desktop/src/profile_transfer.rs`](../../../crates/desktop/src/profile_transfer.rs))
- **sid-browser** — No: No full profile backup or migration feature
- **Chrome** — No: No tool to back up or migrate a whole profile (sync or manual folder copy) †
- **Edge** — No: No profile backup or migration tool (substituted by sync) †
- **Safari** 🟡 Partial: No per-profile backup file. iCloud sync, Time Machine, data export †
- **Firefox** ✅ Yes: Local backup file: on macOS from 154, restorable across Windows and Linux. Including passwords requires encryption ([firefox.com](<https://www.firefox.com/en-US/firefox/154.0/releasenotes/>))
- **Brave** — No: No UI for backing up or transferring a whole profile (copy the folder manually) †
- **Aside** — No: No backup/restore of chat or task history; copying the ~/.aside folder to a new device is also unsupported ([docs.aside.com](<https://docs.aside.com/help/devices.md>))
