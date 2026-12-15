# System integration

[← Guide](../README.md)

11 features. ✅ Yes · 🟡 Partial · 🧩 Extension · 🖼️ UI only · — No · ❔ Unknown

| Feature | Sid | sid-browser | Chrome | Edge | Safari | Firefox | Brave | Aside |
|---|---|---|---|---|---|---|---|---|
| [Can be set as default browser](#sys-default_browser) | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Dock / taskbar menu and shortcuts](#sys-dock) | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Web notifications / web push](#sys-notifications) | ❔ | ❔ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Media keys and OS Now Playing](#sys-media_keys) | ❔ | ❔ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [OS share sheet / share page](#sys-share) | 🟡 | — | 🟡 | ✅ | ✅ | ✅ | ✅ | ❔ |
| [Hold-to-quit or confirm before quitting](#sys-hold_quit) | ✅ | ✅ | ✅ | 🟡 | — | ✅ | ✅ | ❔ |
| [Uses OS keychain / Touch ID / Windows Hello](#sys-keychain) | 🟡 | 🟡 | ✅ | ✅ | ✅ | 🟡 | ✅ | ✅ |
| [Keeps running after the last window closes / background apps](#sys-background) | 🟡 | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ | ✅ |
| [Exclude browser window from screen capture](#sys-capture_hide) | 🟡 | ✅ | — | 🟡 | — | — | 🟡 | ❔ |
| [Managed / enterprise policies](#sys-policies) | ✅ | — | ✅ | ✅ | ✅ | ✅ | ✅ | 🟡 |
| [Reset settings to defaults](#sys-reset) | ✅ | ✅ | ✅ | ✅ | — | ✅ | ✅ | ❔ |
| **Score** | **59** | **59** | **86** | **91** | **73** | **86** | **95** | **59** |

## Details

† marks a cell filled from background knowledge, not re-checked for this guide.

<a id="sys-default_browser"></a>

### Can be set as default browser

`sys.default_browser`

- **Sid** ✅ Yes: Set as default browser from settings or the top notice bar (macOS registration; system settings on failure) ([`crates/desktop/src/window/default_browser.rs:35`](../../../crates/desktop/src/window/default_browser.rs#L35)). Written on 2026-12-06, not run: on Windows the registry entries the installer also writes, with Make Default opening Settings > Default apps; on Linux the desktop file and icons with `xdg-settings` and `xdg-mime` (in Flatpak a note to use the desktop's settings) ([`crates/desktop/src/app/default_browser/windows.rs`](../../../crates/desktop/src/app/default_browser/windows.rs), [`crates/desktop/src/app/default_browser/linux.rs`](../../../crates/desktop/src/app/default_browser/linux.rs))
- **sid-browser** ✅ Yes: Set as default browser from the Sid menu or settings (`apps/macos/Sources/App/App/SidBrowserApp.swift:122@ff2938f8`)
- **Chrome** ✅ Yes: Settings > Default browser †
- **Edge** ✅ Yes: Settings > Default browser †
- **Safari** ✅ Yes: Default web browser in System Settings > Desktop & Dock ([support.apple.com](<https://support.apple.com/guide/safari/toc>))
- **Firefox** ✅ Yes: Set as default browser. 159: macOS app sign-in pages also go to Firefox instead of Safari ([firefox.com](<https://www.firefox.com/en-US/firefox/159.0/releasenotes/>))
- **Brave** ✅ Yes: Set as default browser †
- **Aside** ✅ Yes: Presumed inherited from Chromium default browser setting †

<a id="sys-dock"></a>

### Dock / taskbar menu and shortcuts

`sys.dock`

- **Sid** 🟡 Partial: Dock menu with New Window and New Private Window, for the last-used profile, on macOS ([`crates/desktop/src/keymap.rs`](../../../crates/desktop/src/keymap.rs)). Built, not run (2026-12-06): on Windows a taskbar jump list (New Window, New Private Window and Recently closed from the last-used profile) and the progress of downloads on each window's taskbar button; on Linux the launcher's New Window and New Private Window actions and an app id the launcher matches windows by ([`crates/desktop/src/app/jump_list.rs`](../../../crates/desktop/src/app/jump_list.rs), [`crates/desktop/src/app/taskbar.rs`](../../../crates/desktop/src/app/taskbar.rs), [`progress/windows-linux.md`](../progress/windows-linux.md))
- **sid-browser** ✅ Yes: Dock menu (new window, private window etc.) (`apps/macos/Sources/App/App/SidBrowserApp.swift:496@ff2938f8`)
- **Chrome** ✅ Yes: Dock menu: new window, Incognito, profile. Jump list on Windows †
- **Edge** ✅ Yes: Dock menu (new window, InPrivate), Windows jump list and taskbar pinning †
- **Safari** ✅ Yes: New window, new Private window and open window list in the Dock menu †
- **Firefox** ✅ Yes: New window and new Private window in the Dock menu †
- **Brave** ✅ Yes: Dock and taskbar menus †
- **Aside** ✅ Yes: Presumed inherited from Chromium macOS Dock and Windows taskbar menus †

<a id="sys-notifications"></a>

### Web notifications / web push

`sys.notifications`

- **Sid** ❔ Unknown: A Notifications permission item exists, but whether CEF actually displays notifications or web push is unverified ([`crates/engine-cef/src/client/permissions.rs:146`](../../../crates/engine-cef/src/client/permissions.rs#L146)). On Linux an `org.freedesktop.Notifications` path shows the site's host on the first line and lets a tag replace its notification (built, not run, 2026-12-06; [`crates/desktop/src/app/notifications/linux.rs`](../../../crates/desktop/src/app/notifications/linux.rs)); Windows toasts are not built
- **sid-browser** ❔ Unknown: Site notification permission and Alerts helper exist. Whether CEF actually displays macOS notifications is unverified † (`apps/macos/Sources/App/Browser/SitePermissions.swift:122@ff2938f8`, `apps/macos/scripts/build.sh:207@ff2938f8`)
- **Chrome** ✅ Yes: Web push, quieter notification UI, automatic revocation of notification permissions from abusive sites †
- **Edge** ✅ Yes: Web notifications and push, automatic unsubscription of malicious origins (restorable) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>))
- **Safari** ✅ Yes: Web Push as macOS notifications. Includes web app and Notify Me notifications ([9to5mac.com](<https://9to5mac.com/2026/09/28/macos-27-how-to-use-the-new-notify-me-feature-in-safari/>))
- **Firefox** ✅ Yes: Web Push. From 149, blocks notifications and revokes permission for malicious sites flagged by Safe Browsing ([firefox.com](<https://www.firefox.com/en-US/firefox/149.0/releasenotes/>))
- **Brave** ✅ Yes: Web notifications and push (push may require a setting) †
- **Aside** ✅ Yes: Web notification permission + agent completion notifications (custom sound) ([docs.aside.com](<https://docs.aside.com/changelog/components.md>))

<a id="sys-media_keys"></a>

### Media keys and OS Now Playing

`sys.media_keys`

- **Sid** ❔ Unknown: No app code. Media key integration of Chromium MediaSession unverified †
- **sid-browser** ❔ Unknown: No app code. Whether Chromium handles media keys by default needs verification by execution † (`docs/chrome-ux-checklist.md:26`)
- **Chrome** ✅ Yes: Media keys and macOS Now Playing integration †
- **Edge** ✅ Yes: Media keys and Now Playing integration †
- **Safari** ✅ Yes: Media keys and Now Playing integration †
- **Firefox** ✅ Yes: Media keys and macOS Now Playing †
- **Brave** ✅ Yes: Media keys and Now Playing †
- **Aside** ✅ Yes: Presumed inherited from Chromium media key and Now Playing integration †

<a id="sys-share"></a>

### OS share sheet / share page

`sys.share`

- **Sid** 🟡 Partial: File > Share Page… opens the macOS share sheet for the active web page; other pages are refused ([`crates/desktop/src/window/menu.rs`](../../../crates/desktop/src/window/menu.rs)). Built, not run (2026-12-06): on Windows the system share panel with the page's title and address, on Linux a prompt with Copy Link and Send by Mail ([`crates/desktop/src/app/share/windows.rs`](../../../crates/desktop/src/app/share/windows.rs), [`crates/desktop/src/app/share/linux.rs`](../../../crates/desktop/src/app/share/linux.rs))
- **sid-browser** — No: No macOS share sheet integration (substituted by link copy and QR)
- **Chrome** 🟡 Partial: 'Cast, save, and share' menu (copy link, QR, send to devices, Cast). OS share sheet integration is limited †
- **Edge** ✅ Yes: Copy link and OS share from the toolbar share button †
- **Safari** ✅ Yes: macOS share sheet and AirDrop from the Share button †
- **Firefox** ✅ Yes: macOS native share picker from 159 (preview, recent contacts, multiple tabs) ([firefox.com](<https://www.firefox.com/en-US/firefox/159.0/releasenotes/>))
- **Brave** ✅ Yes: Address bar Share menu (can be set to hidden) ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="sys-hold_quit"></a>

### Hold-to-quit or confirm before quitting

`sys.hold_quit`

- **Sid** ✅ Yes: On macOS ⌘Q is held about 1.5 seconds to quit (since 1.30.0, 2026-12-11): a short press shows 'Hold ⌘Q to Quit', the windows hide once the time is up and Sid quits when the keys come up; two quick presses also quit, and Quit Sid in the menu quits at once. Settings > On Startup > Hold ⌘Q to quit (on by default), beside 'Warn before quitting' (off by default), a confirmation dialog. A system-wide ⌥⇧Space (Settings > Accessibility > Ask Sid from any app, 1.33.0) opens a small box over any app whose question runs in the agent panel (2026-12-11, built, not run) ([`crates/desktop/src/app/hold_quit.rs`](../../../crates/desktop/src/app/hold_quit.rs), [`crates/desktop/src/window/settings/prompts.rs`](../../../crates/desktop/src/window/settings/prompts.rs), [`crates/desktop/src/app/ask_anywhere.rs`](../../../crates/desktop/src/app/ask_anywhere.rs))
- **sid-browser** ✅ Yes: Warn Before Quitting: must hold ⌘Q to quit, confirmation when a terminal is running (`apps/macos/Sources/App/App/SidBrowserApp.swift:501@ff2938f8`)
- **Chrome** ✅ Yes: macOS: Chrome menu 'Warn Before Quitting (⌘Q)' - must be held to quit †
- **Edge** 🟡 Partial: Setting to confirm before closing a window with multiple tabs. A hold-to-quit method is unconfirmed †
- **Safari** — No: No ⌘Q confirmation or press-and-hold. Only a workaround of changing the app shortcut ([flaviocopes.com](<https://flaviocopes.com/safari-warn-before-quit/>))
- **Firefox** ✅ Yes: Setting to confirm before quitting with ⌘Q †
- **Brave** ✅ Yes: macOS 'Warn before quitting(⌘Q)', warning when closing multiple tabs †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="sys-keychain"></a>

### Uses OS keychain / Touch ID / Windows Hello

`sys.keychain`

- **Sid** 🟡 Partial: Stores the per-profile encryption key (32 bytes) and proxy password in the OS credential store. On macOS, Touch ID or the Mac password is required before a saved card is filled ([`crates/desktop/src/private_data/presence.rs`](../../../crates/desktop/src/private_data/presence.rs), [`crates/desktop/src/private_data/keychain.rs:56`](../../../crates/desktop/src/private_data/keychain.rs#L56)). Built, not run (2026-12-06): on Windows Windows Hello (face, fingerprint or PIN) asks before a saved card is filled or a saved password is shown, copied or exported, and the Credential Manager holds the keys; on Linux the Secret Service over D-Bus holds them, but there is no way to ask who is at the computer, so saved passwords stay hidden there ([`crates/desktop/src/private_data/presence/windows.rs`](../../../crates/desktop/src/private_data/presence/windows.rs), [`crates/desktop/src/private_data/keychain/linux.rs`](../../../crates/desktop/src/private_data/keychain/linux.rs), [`progress/windows-linux.md`](../progress/windows-linux.md))
- **sid-browser** 🟡 Partial: Password, card and Vault secrets in Keychain, Touch ID before viewing. Cookie encryption uses mock keychain (`apps/macos/Sources/App/Profiles/OwnerCheck.swift:12@ff2938f8`, `apps/macos/Sources/Chromium/ChromiumEngine.mm:316@ff2938f8`, `apps/macos/Sources/App/App/SidBrowserApp.swift:401@ff2938f8`)
- **Chrome** ✅ Yes: macOS Keychain (Safe Storage) and Touch ID, Windows Hello integration †
- **Edge** ✅ Yes: macOS Keychain and Touch ID, Windows Hello (authentication for saved password access) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** ✅ Yes: Keychain, Passwords app, Touch ID (AutoFill, Private lock) ([support.apple.com](<https://support.apple.com/105028>))
- **Firefox** 🟡 Partial: Passwords in Firefox's own store (encrypted); OS authentication used for viewing and passkeys †
- **Brave** ✅ Yes: OS keychain and Touch ID/Windows Hello †
- **Aside** ✅ Yes: Touch ID/Windows Hello. Device key in Secure Enclave/TPM (software if absent) ([docs.aside.com](<https://docs.aside.com/help/get-started.md>))

<a id="sys-background"></a>

### Keeps running after the last window closes / background apps

`sys.background`

- **Sid** 🟡 Partial: A macOS setting (on by default) keeps the app running after the window is closed ([`crates/browser-core/src/preferences/runtime.rs:20`](../../../crates/browser-core/src/preferences/runtime.rs#L20)). Built, not run (2026-12-06): a Windows tray icon and a Linux notification-area icon (Open Sid, New Window, New Private Window, Settings, Quit) while the setting is on, which is off by default there; on Linux only where a tray host exists, so the last window still quits Sid on a desktop with none, and the keeper window that holds the process is the least certain part ([`crates/desktop/src/app/tray.rs`](../../../crates/desktop/src/app/tray.rs), [`progress/windows-linux.md`](../progress/windows-linux.md))
- **sid-browser** ✅ Yes: Settings > System: keeps running in the background after the window is closed. Windowless background mode for CLI (`apps/macos/Sources/App/App/SidBrowserApp.swift:474@ff2938f8`)
- **Chrome** ✅ Yes: Windows has a setting to keep running background apps; macOS keeps the app running after windows are closed †
- **Edge** ✅ Yes: Windows Startup boost and background running, auto-start option on managed devices (156~158) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>))
- **Safari** ✅ Yes: App stays running after all windows are closed; web push arrives even when Safari is quit †
- **Firefox** ✅ Yes: App stays running after the window is closed (macOS); setting to launch at login from 156 ([firefox.com](<https://www.firefox.com/en-US/firefox/156.0/releasenotes/>))
- **Brave** ✅ Yes: Setting to keep the app running in the background after windows close (Windows) †
- **Aside** ✅ Yes: keep-tasks-running setting, Mini Popup global shortcut that opens from any app ([docs.aside.com](<https://docs.aside.com/changelog/native.md>))

<a id="sys-capture_hide"></a>

### Exclude browser window from screen capture

`sys.capture_hide`

- **Sid** 🟡 Partial: 'Stealth mode' excludes the window from capture on macOS and Windows (not Linux, which offers no way). Capture on macOS 15+ may ignore it (unverified). The Windows code (`SetWindowDisplayAffinity`) did not compile before 2026-12-06 and was fixed there; it was never run ([`crates/desktop/src/pages/settings/privacy.rs:127`](../../../crates/desktop/src/pages/settings/privacy.rs#L127), [`crates/desktop/src/app/capture.rs`](../../../crates/desktop/src/app/capture.rs))
- **sid-browser** ✅ Yes: Stealth mode: excludes all windows from screenshots, recording and screen sharing (menu bar and Dock remain visible) (`apps/views/ui/shell/settings/privacy.js:123`, `apps/macos/Sources/App/Privacy/Stealth.swift:9@ff2938f8`)
- **Chrome** — No: No user setting to hide windows from screen capture †
- **Edge** 🟡 Partial: Only screen capture blocking and watermarks via business policy (no setting for personal users) ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-archive-stable-channel>))
- **Safari** — No: No setting to hide windows from screen sharing †
- **Firefox** — No: No setting to hide windows from screen sharing †
- **Brave** 🟡 Partial: Windows Recall capture blocked by default; Private/Tor screenshots marked sensitive ([raw.githubusercontent.com](<https://raw.githubusercontent.com/brave/brave-browser/master/CHANGELOG_DESKTOP.md>))
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †

<a id="sys-policies"></a>

### Managed / enterprise policies

`sys.policies`

- **Sid** ✅ Yes: Reads a policy an administrator deploys: a managed preferences plist at `/Library/Managed Preferences/com.sid.browser.plist` on macOS, `%ProgramData%\Sid\policy.json` on Windows, `/etc/sid/policy.json` on Linux. Chrome's names where Chrome has one: URLBlocklist and URLAllowlist (Chrome's pattern format; a blocked page shows Sid's Site blocked page), PasswordManagerEnabled, AutofillAddressEnabled, AutofillCreditCardEnabled, BlockThirdPartyCookies, DeveloperToolsAvailability, HomepageLocation; Sid's HttpsOnly and AiFeaturesEnabled; and private windows, screen-capture hiding, keep running, secure DNS. A set policy wins over the person's choice without overwriting it, and sid://settings/system/policy lists what is in force (2026-12-04, compiled, not run) ([`crates/browser-core/src/preferences/policy.rs`](../../../crates/browser-core/src/preferences/policy.rs), [`crates/browser-core/src/url_filter.rs`](../../../crates/browser-core/src/url_filter.rs), [`crates/engine-cef/src/policy.rs`](../../../crates/engine-cef/src/policy.rs))
- **sid-browser** — No: No code handling enterprise policy (Managed Preferences)
- **Chrome** ✅ Yes: Chrome Enterprise policies and cloud management (chrome://policy) †
- **Edge** ✅ Yes: Extensive group policies and the Edge management service ([learn.microsoft.com](<https://learn.microsoft.com/en-us/deployedge/microsoft-edge-relnote-stable-channel>))
- **Safari** ✅ Yes: Deploy Safari settings and restrictions with MDM configuration profiles and declarative device management †
- **Firefox** ✅ Yes: Enterprise Policies(policies.json·MDM) †
- **Brave** ✅ Yes: Group Policy/management policies (including Brave-specific policies) †
- **Aside** 🟡 Partial: Enterprise plan seats, team settings, shared profile/Vault controls. No MDM policy documentation ([aside.com](<https://aside.com/pricing>))

<a id="sys-reset"></a>

### Reset settings to defaults

`sys.reset`

- **Sid** ✅ Yes: Settings > Reset settings (on macOS also turns off Stealth mode) ([`crates/desktop/src/pages/settings/system.rs:100`](../../../crates/desktop/src/pages/settings/system.rs#L100))
- **sid-browser** ✅ Yes: Settings > Reset: reset (unpin, cookies, extension options) (`apps/views/ui/shell/settings/reset.js:52`)
- **Chrome** ✅ Yes: Settings > Reset settings > Restore settings to their original defaults †
- **Edge** ✅ Yes: Settings > Reset settings †
- **Safari** — No: No bulk reset button. Substitute: delete history and website data, remove extensions †
- **Firefox** ✅ Yes: about:support > Refresh Firefox †
- **Brave** ✅ Yes: Reset settings †
- **Aside** ❔ Unknown: Not mentioned in public materials (docs, changelog, press) †
