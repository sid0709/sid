# Sid on Windows and Linux

What each system gets, how the code is arranged, how to build every installer, and what no one has run yet. Written on a Mac on 2026-12-06: **nothing here has run on Windows or Linux.** The Mac type-checks the code of both systems (below). `.github/workflows/platform.yml` was meant to be the first real compile, test and package; it was removed on 2026-12-20, because only the signed Mac app ships (docs/release.md) and GitHub now only checks that the code compiles on Ubuntu (`.github/workflows/ci.yml`). Where this says "CI" below, it means that removed workflow (`git log -p -- .github/workflows/platform.yml` has it); every step still works by hand on a Windows or Linux machine. Where this says "not run", the first run is the check.

What is still open on both is in `docs/open-gaps.md`.

## What each system gets

| Feature | macOS (the model) | Windows | Linux |
|---|---|---|---|
| Menu with New Window and New Private Window | Dock menu | Taskbar **jump list** tasks; `--new-window` and `--new-private-window` are handed to the running Sid | `.desktop` actions (right click on the launcher); the same flags |
| Sign-in and payment popups (`window.open`) | kept with their opener | the same: the popup waits in a hidden child window until its tab takes it | open as tabs without the opener |
| Extension popups and side panels (Chrome style) | a window of its own over Sid's | a child window of Sid's window over its pages (`host/windows/child.rs`): a popup closes on Escape, its own button or a press outside; a side panel stays hidden until its page has loaded | not available |
| Full screen | the page's window goes over the screen | F11; a page's full screen takes the whole window with only the page (`window/full_screen.rs`) | F11 |
| Menus past the window's edges | toolbar menus: a panel of their own; context menus: the system's | both in a panel of their own (`chrome/popup/toolbar/panel/windows.rs`; the Mac's is `panel.rs`), over the window and the page | drawn in the window |
| HutchPet, the sloth | a bare window over every app, moved by dragging; the system's menu | the same (`platform_windows::panel` and `popup_menu`) | a window of its own; no menu |
| App icon | `AppIcon.icns` in the bundle | the sloth without the tile (`assets/icon/AppIcon-Windows.svg`), written into `SID.exe` with the name at packaging (`packaging/windows/brand_exe.py`) | desktop file and icons |
| Recently closed tabs | Tabs menu | Jump list category "Recently closed" (the last-used profile's list, not private windows, not container tabs) | Tabs menu only |
| Download progress | none | **Taskbar button progress bar** (green, yellow when all are paused, moving when a size is unknown) | none |
| OS credential store | Keychain | **Credential Manager** (generic credentials `service/account`) | **Secret Service** over D-Bus (GNOME Keyring, KWallet, KeePassXC), no `secret-tool` program needed |
| Check before showing, copying or exporting passwords, filling a card | Touch ID or the Mac password | **Windows Hello** (face, fingerprint or PIN) | none: saved passwords stay hidden, cards fill as before |
| Keep running after the last window closes | setting, on by default | setting, off by default; **tray icon** with Open Sid, New Window, New Private Window, Settings, Quit; a hidden 1 by 1 window keeps GPUI's event loop alive | setting, off by default, only where the desktop shows tray icons (StatusNotifierItem + dbusmenu); the same menu |
| Share page | share sheet | **Windows share UI** (`IDataTransferManagerInterop`) | a prompt with Copy Link and Send by Mail (`mailto:` through `xdg-open`) |
| Default browser | `register_url_scheme` | registry entries under `HKCU` (Settings > Default apps lists Sid); "Make Default" then opens that page, because Windows lets only the person choose | desktop file and icons in `~/.local/share`, then `xdg-settings` and `xdg-mime`; inside Flatpak it says to choose Sid in the desktop's settings |
| Hide windows from screen capture (Stealth mode) | `NSWindow.sharingType` (once per window on macOS 15+) | `SetWindowDisplayAffinity(WDA_EXCLUDEFROMCAPTURE)`, Windows 10 2004 and later | **not possible**: neither X11 nor Wayland has such a call (see below), so the setting is not offered |
| Media keys and the system's media card | Sid's Now Playing item (`app/media/macos.rs`) | Chromium's own (`HardwareMediaKeyHandling`); Sid adds no second item | not built |
| Web notifications | Notification Center | **toasts** (`platform_windows::toast`): Sid names itself under `HKCU\Software\Classes\AppUserModelId\Sid.Browser` the first time, the site's host in small letters, a tag replaces its toast; pressing a toast does nothing yet | **freedesktop notifications** (`org.freedesktop.Notifications`), the site's host on the first line, a tag replaces its notification |
| Page bridge (sign-in saving, autofill suggestions, media controls, notification wrapper) | yes | yes (compiled; never run) | yes (compiled; never run) |
| Single instance | LaunchServices | named pipe in the data folder | Unix socket in the data folder |
| In-app update | `.app` replaced | the folder replaced by a helper (the MSI's folder too) | the tarball's folder replaced; a deb, rpm or Flatpak folder is read-only, so the app says it cannot replace itself there and the package manager updates it (the message still points at the releases page) |

Korean: every new text has Korean in `crates/desktop/src/locale/ko/platform.rs`. The platform crates' own sentences (their errors) are English and reach Korean through `locale::message`, which looks the whole sentence up; the ones a person can meet are in that table.

## How the code is arranged

All operating-system code that can be isolated lives in two **leaf crates**, written in pure Rust (the `windows` crate; `zbus`), so that a Mac can type-check both:

- `crates/platform-windows`: `app_id`, `taskbar`, `jump_list`, `hello`, `credentials`, `tray`, `share`, `shortcut`, `default_browser`, `toast` (`speech` and `download_drag` were added by other streams), and for the pages inside a window `region` (their shape) and `shade` (the shadows that fall on them).
- `crates/platform-linux`: `secret_service`, `tray` (StatusNotifierItem and dbusmenu), `default_browser`, `notifications`, `share`, `sandbox`.

Every function exists on every system and returns `Unsupported` where it does not apply, so `crates/desktop` calls them with a tiny `cfg` at the last step. The glue in `desktop` is written to compile everywhere and run its tests everywhere (`#[cfg(any(target_os = "windows", test))] mod ...`), so the Mac type-checks and tests it too:

| Glue in `crates/desktop/src` | Uses |
|---|---|
| `private_data/keychain/{windows,linux}.rs`, `vault/credentials/{windows,linux}.rs` | `credentials`, `secret_service` |
| `private_data/presence/windows.rs` | `hello` |
| `app/default_browser/{windows,linux}.rs` | `default_browser` |
| `app/share/{windows,linux}.rs`, `app/hwnd.rs` | `share` |
| `app/jump_list.rs`, `app/taskbar.rs` | `jump_list`, `taskbar` |
| `app/tray.rs`, `app/instance/keeper.rs` | `tray` of both |
| `app/notifications/{windows,linux}.rs` | `toast`, `notifications` |
| `app.rs` | `app_id::set_process_app_id` before the first window; `linux_app_id()` for every window |

The engine (`crates/engine-cef`) and GPUI have their own `cfg` code for each system; `docs/architecture.md` describes how pages are hosted: a child window on Windows, an off-screen render painted by GPUI on Linux (windowless CEF), a view on macOS.

### Checking from a Mac

```sh
rustup target add x86_64-pc-windows-gnu x86_64-unknown-linux-gnu x86_64-pc-windows-msvc
brew install mingw-w64                       # the C compiler `ring` needs for the Windows target
python3 packaging/cross_check.py             # the platform crates, engine-cef and desktop (with its tests), for both systems
python3 packaging/cross_check.py --dry-run   # what it would run
```

`engine-cef` is built against CEF's documentation stubs (`--features check-only`), which need no SDK; the `cef` crate picks its Windows or Linux bindings by `target_os`, so the types are the real ones. For Linux there is no C cross compiler: the script gives the build scripts a stand-in compiler that only creates the object files they ask for (`cargo check` never links). The same works for the whole `desktop` crate (`python3 packaging/cross_check.py desktop`: GPUI, the Windows and the X11 and Wayland backends included). This found real mistakes in code written on the Mac: the keyboard handler's `os_event` type, `u32` against `i32` in CEF enum values, CEF's `HWND` being a struct, `HandleError` not being a `std::error::Error`, the page's QR code (pure Rust) being gated to macOS while its two menu entries were not, and, the biggest, **`xattr` 0.2.3 (GPUI's http client) not compiling on Linux with `libc` 0.2.191**: nothing that depends on GPUI built on Linux until `third_party/xattr` replaced it. It does not link or run anything.

### The design rules that keep Chromium's sandbox

Sid never starts with `--no-sandbox`. On Windows the sandbox broker comes from CEF's `bootstrap.exe` (`SID.exe`), which is why the app is a DLL. On Linux the sandbox is the user-namespace one, or `chrome-sandbox` (setuid root) when the CEF build has it. Details per package below.

## Windows

### Files and installers

| File | What it is |
|---|---|
| `SID-windows-x86_64.zip` | The portable folder (`SID.exe` is CEF's `bootstrap.exe` with Sid's icon and version information; `SID.dll` is the app; the CEF runtime; `.sid-package`). Unzip anywhere and run. |
| `SID-windows-x86_64.msi` | A per-user installer (WiX 5): `%LOCALAPPDATA%\Programs\Sid`, no administrator, no UAC, a Start Menu shortcut with the AppUserModelID `Sid.Browser`, the default-browser registry entries, clean uninstall (profiles in `%LOCALAPPDATA%\SID` stay). Updates replace the folder from inside the app, like the zip's. |
| `winget/*.yaml` | winget manifests (`Sid.Sid`), filled from `SHA256SUMS`. |

Build, on Windows, in this order (`packaging/windows/NOTES.md` has the details and the decisions):

```sh
dotnet tool install --global wix --version 5.0.2
wix extension add --global WixToolset.Util.wixext/5.0.2
python3 packaging/build.py                    # target/SID-windows and the zip
python3 packaging/windows/brand_exe.py        # icon, version information, Authenticode when set up, new zip
python3 packaging/windows/build_msi.py        # the MSI (--strict-validation fails on ICE findings)
python3 packaging/windows/winget.py --url-base https://github.com/<owner>/<repo>/releases/download/v<version>
```

For a release, `python packaging\release_windows.py build` runs the build and the installer and checks them for the Mac to sign ([release.md](release.md), "The Windows files"). Every script has `--dry-run`. CI (`package-windows`) runs the same steps and uploads `target/dist/*/*`. Tests: `python3 -m unittest discover -s packaging/windows/tests` (94 tests, Python 3.9+ with PyYAML).

### Default browser

Windows does not let a program become the default; it lets the person choose in Settings. `platform_windows::default_browser::register` writes, under `HKEY_CURRENT_USER` only, the class `SidHTML`, `Software\Clients\StartMenuInternet\Sid` with `Capabilities` (URL associations `http` and `https`, file associations `.htm .html .shtml .xht .xhtml`) and `Software\RegisteredApplications`, then tells the shell. The MSI writes the same values (a test, `packaging/windows/tests/test_wxs.py`, compares the two lists). "Make Default" registers and opens `ms-settings:defaultapps?registeredAppUser=Sid`.

### Jump list, taskbar, tray, share, Windows Hello

- The AppUserModelID is `Sid.Browser`, set at start (`app.rs`), written into the Start Menu shortcut and the registry, so the taskbar groups every Sid window under one button and the jump list belongs to it.
- The jump list is rebuilt about twice a second only when the last-used profile's recently closed list changed. Choosing an entry runs `SID.exe --new-window` (and so on) which hands the launch to the running Sid. The shell keeps the list after Sid quits: it is Windows' "recent items" setting that decides whether pages show (`Settings > Personalization > Start > Show recently opened items`); with that off only the tasks show.
- The taskbar progress bar follows the downloads of the profile, on each window of it.
- The tray icon lives on a thread of its own with a hidden top-level window (a message-only window would never see `TaskbarCreated`, so the icon would vanish when Explorer restarts). Its events are read from the engine loop.
- Share: the system panel needs the window's `HWND`; it is registered for one request and removed after.
- Windows Hello uses `UserConsentVerifier`, which also accepts a PIN. A PC with neither Hello nor a PIN cannot show passwords (it says so); that is the same stance as macOS without a password.
- `Credential Manager` keeps at most 2,560 bytes in one item; the profile key and the proxy password fit, and the Vault's private notes longer than that are not kept (as before).

### Capture exclusion

`Settings > Privacy > Stealth mode` calls `SetWindowDisplayAffinity` with `WDA_EXCLUDEFROMCAPTURE` on every Sid window and on the extension windows CEF makes. It needs Windows 10 version 2004 or later; on older versions Windows shows a black window in captures instead, which is the documented fallback. Capture tools that read the GPU output below the compositor may still see the window.

### Not built

`ARM64` packaging (the scripts pass `-arch arm64` through, no CEF ARM64 SDK was at hand); a code-signed build until a certificate exists.

## Linux

### Files and installers

| File | What it is | Sandbox |
|---|---|---|
| `SID-linux-x86_64.tar.gz` | The folder (`sid`, `libcef.so`, the runtime, `.sid-package`). `install-user.sh` adds a launcher and icons to `~/.local/share` without root. | user namespaces, or `chrome-sandbox` if you make it `root:root` mode 4755 |
| `SID-linux-x86_64.AppImage` | One file. `AppRun` sets `LD_LIBRARY_PATH` and starts `sid`. | user namespaces only (an AppImage cannot be setuid) |
| `SID-linux-x86_64.deb` and `.rpm` | `/opt/sid`, `/usr/bin/sid`, desktop file, icons, AppStream metainfo; `postinst` makes `chrome-sandbox` `root:root 4755` and installs the AppArmor profile (below). Built with `nfpm`. | setuid helper, or user namespaces |
| `SID-linux-x86_64.flatpak` | `org.sid.browser` on the freedesktop 25.08 runtime, started through `zypak-wrapper`. | zypak, which asks the Flatpak portal to start each sandboxed process |

Build, on Linux:

```sh
python3 packaging/build.py                    # target/SID-linux and the tarball
python3 packaging/linux/build_linux.py appimage   # needs appimagetool
python3 packaging/linux/build_linux.py deb        # needs nfpm
python3 packaging/linux/build_linux.py rpm
python3 packaging/linux/build_linux.py flatpak    # needs flatpak-builder and the Flathub remote
sh packaging/linux/smoke.sh target/SID-linux 20   # does it start (xvfb-run on a machine without a screen)
```

The CI pins `nfpm` 2.49.0 and `appimagetool` 1.9.1 by sha256. Tests: `python3 -m unittest discover -s packaging/linux/tests`.

### The sandbox, honestly

- **Ubuntu 23.10 and later** refuse unprivileged user namespaces to programs without an AppArmor profile; Chromium then stops with "No usable sandbox!". The deb and rpm install `/etc/apparmor.d/sid` (`userns`, nothing else confined) when AppArmor 4 is present. The AppImage and the tarball have no profile: either copy `packaging/linux/apparmor/sid-appimage.example` with the path of the file, or `sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0` for a test. Do not add `--no-sandbox`.
- **Flatpak** has neither namespaces nor setuid for the app; zypak is the supported way for Chromium-based apps and is what Brave's manifest uses. It works once installed (not from `flatpak-builder --run`). `ZYPAK_CEF_LIBRARY_PATH` names `libcef.so`.
- **Wayland and X11.** GPUI picks Wayland when `WAYLAND_DISPLAY` is set and X11 otherwise (`--socket=wayland` plus `fallback-x11` in the Flatpak). Every window sets its `app_id` (Wayland) and class (X11) to `org.sid.browser`, which is the desktop file's `StartupWMClass`, so the launcher's icon and grouping match; without it GNOME and KDE show a generic icon. Pages are painted from CEF's off-screen frames, so the page's right-click menus and pop-up lists are Sid's own, input method editors depend on GPUI's text input, and `--ozone-platform` options of Chromium are not used. Fractional scaling follows GPUI.

### Flatpak permissions

Listed with a reason next to each in `packaging/linux/flatpak/org.sid.browser.yml`: network, IPC, Wayland and fallback X11, DRI (GPU), PulseAudio, the Secret Service, the StatusNotifierWatcher, notifications, FileManager1 ("Show in folder") and `xdg-download`. **Not** granted: home or host files (the file chooser portal hands over only what is picked), all devices (so a camera in web pages needs `flatpak override --user --device=all org.sid.browser`), X11 outright, printing, Bluetooth, system buses, MPRIS (the name CEF registers is not known until a run). What works and what does not under Flatpak (default browser, updates, GPU drivers, single instance) is at the end of that file.

### Default browser, tray, keyring, share

- `platform_linux::default_browser::register` writes `~/.local/share/applications/org.sid.browser.desktop` and the icons, then `xdg-settings set default-web-browser org.sid.browser.desktop` and `xdg-mime default ...`; an AppImage registers itself (the file, not the temporary mount). The deb and rpm install the same desktop file system-wide and add `x-www-browser` and `gnome-www-browser` alternatives at a low priority.
- The tray needs a desktop that shows StatusNotifierItems: KDE Plasma, Xfce, Cinnamon, MATE and Budgie do; GNOME needs the AppIndicator extension (Ubuntu ships it). When none is running the setting does nothing and closing the last window quits Sid, so it never keeps running where nobody can reach it. GPUI ends its event loop with the last window on X11 and Wayland, so while the setting is on Sid keeps a transparent 1 by 1 window far off the screen; some compositors list it in the window switcher, and if that shows, turn the setting off. This is the least certain part of Linux support.
- The Secret Service is reached over D-Bus with `zbus`; items carry the `service` and `account` attributes `secret-tool` used, so keys stored by an earlier build are found. A locked keyring is unlocked through the desktop's own prompt.
- Share offers Copy Link and Send by Mail (a `mailto:` handed to `xdg-open`).
- The user check for saved passwords is absent on Linux: there is no desktop-wide way to ask for the person's password. polkit with an action file would do it for the deb and rpm (not for the AppImage or Flatpak); it is a good next step and not built.

### Capture exclusion on Linux

There is no way to do it. X11 lets every client read the whole screen; Wayland has no per-window exclusion either (screen sharing goes through the portal, where the person picks what to share and the compositor decides). So Settings does not show Stealth mode on Linux.

## Signing

Everything works unsigned; signing turns on when the secrets exist, and an unsigned build is a success.

| What | Variables (CI secrets) | Where |
|---|---|---|
| Authenticode (`SID.exe`, `SID.dll`, the MSI) | a certificate: `SID_WINDOWS_CERT_PFX_BASE64` (the `.pfx`, base64) and `SID_WINDOWS_CERT_PASSWORD`; or Azure Trusted Signing: `SID_TRUSTED_SIGNING_ENDPOINT`, `_ACCOUNT`, `_PROFILE`, `_DLIB` and `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET` | `packaging/sign.py` (`sign_authenticode`), called by `brand_exe.py` and `build_msi.py` |
| GPG (`.asc` beside the tarball, AppImage, deb, rpm, flatpak and `SHA256SUMS`) | `SID_GPG_PRIVATE_KEY` (armored or base64), `SID_GPG_PASSPHRASE`, `SID_GPG_KEY_ID` | `sign_gpg`, called by `build_linux.py`; the workflow also runs `sign.py gpg-dist` and writes the public key |
| Updates | `SID_UPDATE_SIGNING_KEY` (secret) and `SID_UPDATE_PUBLIC_KEY` (variable) | `packaging/sign_release.py`; `docs/release.md` |

`python3 packaging/sign.py status` prints which of these are set (names only). SmartScreen warns about an unsigned Windows installer and about a newly signed one until it has a reputation; an EV certificate or Trusted Signing removes that. Nothing is signed for Linux package managers' own repositories: Sid does not host one.

## What could not be verified

Everything that runs: the installers (WiX validation, an install, an upgrade, an uninstall), `nfpm`, `appimagetool`, `flatpak-builder` and zypak, the tray on any desktop, Windows Hello, Credential Manager, the share panel, the jump list, the taskbar bar, the Secret Service against GNOME Keyring, KWallet and KeePassXC, the freedesktop notification server, default-browser registration on either system, the CEF sandbox on Ubuntu 24.04, and the page bridge on either system.

The Mac checks compile-time facts only: `cargo check` of the leaf crates and of `engine-cef` for both systems, the unit tests of the glue (menus, mappings, validation, messages), the Python tests of the packaging scripts, and the YAML of the workflow.

## Manual checks

Run on a clean Windows 10 or 11 machine and on Ubuntu 24.04 (Wayland and X11 sessions), with the CI's artifacts.

Windows

1. Run `SID.exe` from the zip: a window opens, the taskbar button shows Sid's icon, the Task Manager lists one `SID.exe` group.
2. Install the MSI with a double click and with `msiexec /i SID-windows-x86_64.msi /qn`: no UAC prompt; Start Menu has Sid; `.sid-package` is in the folder. Uninstall: the folder is gone, `%LOCALAPPDATA%\SID` stays.
3. Right-click the taskbar button: New window and New private window start windows in the running Sid. Close a few tabs: they appear under "Recently closed" within a few seconds. Turn off "Show recently opened items" in Windows settings: the pages disappear and the tasks stay.
4. Start a large download: the taskbar button shows a green bar that follows it; pause it: yellow; finish: the bar goes.
5. Settings > System > "Continue running background apps when Sid is closed" on, close the last window: the icon stays in the notification area; click it, and each menu line, then Quit Sid. Restart Explorer while it runs: the icon comes back.
6. Settings > Autofill: show a saved password: the Windows Hello prompt appears over Sid (with a PIN only, too); cancel it and the password stays hidden. Fill a saved card the same way. Export passwords asks too.
7. File > Share Page: the Windows share panel opens with the page's title and address.
8. Settings > Default browser > Make Default: Settings opens on Sid's page; choosing Sid for `http` and `https` makes the bar vanish; `.html` files open in Sid.
9. Settings > Privacy > Stealth mode on: a screenshot with the Snipping Tool and a Teams screen share show no Sid window.
10. `signtool verify /pa /v SID.exe SID.dll SID-windows-x86_64.msi` once a certificate is set up.

Linux

11. On GNOME (Wayland) and KDE (X11), start the AppImage and the deb: the launcher and the window show Sid's icon and group together (the `app_id`).
12. With GNOME Keyring or KWallet unlocked, sign in to a site and save the password; restart: the profile opens without a prompt. Lock the keyring: Sid asks the desktop to unlock it. `secret-tool lookup service org.sid.browser.private-data account <hash>` finds the key.
13. Settings > System: background apps on, close the last window: the icon appears (AppIndicator on GNOME); its menu works; with no tray host (a bare window manager) Sid quits as before. Look for a stray 1 by 1 window in the window switcher.
14. File > Share Page: Copy Link puts the address on the clipboard; Send by Mail opens the mail client with the title and address.
15. Settings > Default browser > Make Default: `xdg-settings get default-web-browser` answers `org.sid.browser.desktop`; links from a terminal (`xdg-open https://example.com`) open in Sid. In Flatpak the page says to choose Sid in the desktop settings.
16. A site that shows a notification: it appears with the site's host on its first line; a second one with the same tag replaces the first.
17. On Ubuntu 24.04: the deb starts (the AppArmor profile is installed); the AppImage starts after `sid-appimage.example` or says "No usable sandbox!".
18. The Flatpak starts under zypak and a page loads; check `flatpak run --command=sh org.sid.browser -c 'ls /app/sid'`.
