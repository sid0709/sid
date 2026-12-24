# Windows packaging: notes

Written 2026-12-06 on a Mac, so nothing here has met Windows or WiX yet. The owner's CI run is the real check. What the app itself does on Windows (jump list, tray, Windows Hello, share, default browser) is in `docs/windows-linux.md`.

## What is here

| File | What it does |
|---|---|
| `Sid.wxs` | The per-user MSI (WiX 5): `%LOCALAPPDATA%\Programs\Sid`, no UAC, Start Menu shortcut with the AppUserModelID `Sid.Browser`, the default-browser registry layout, clean uninstall. |
| `build_setup.py` | Builds `crates/windows-setup` with the C runtime inside, brands it, appends the release zip (`packaging/setup_payload.py`), signs it and writes `SID-windows-<arch>-setup.exe`. It is what people download. |
| `build_msi.py` | Checks `target/SID-windows`, writes `Sid.ico` and `Files.wxs` (one component per folder) to a temporary folder, runs `wix build`, then `wix msi validate`, signs through `packaging/sign.py`, copies `SID-windows-<arch>.msi` to `target/dist/<version>/` and rewrites `SHA256SUMS`. |
| `brand_exe.py` | `SID.exe` is CEF's `bootstrap.exe`: this gives it Sid's icon (group id 1, which GPUI loads: `gpui/src/platform/windows/platform.rs`) and version information, and `SID.dll` its version information; signs both; makes the zip and `SHA256SUMS` again. `build.py` calls its `brand` itself, so that an unsigned local build has the icon too. |
| `render_icon.ps1` | Draws `assets/icon/AppIcon-Windows.svg` (the sloth without the tile) into the PNG sizes of the icon, with Windows' own renderer. |
| `winget/*.yaml`, `winget.py` | Manifest templates (schema 1.10.0) and the script that fills them from `SHA256SUMS`. |
| `sidwin_common.py` | Shared helpers (versions, product code, checksums, the signing hook). |
| `tests/` | 94 unit tests. |

## Building, in this order, on Windows

```
python3 packaging/build.py                   # target/SID-windows and the zip
python3 packaging/windows/brand_exe.py       # icon, version information, signing, new zip
python3 packaging/windows/build_msi.py       # the MSI (add --strict-validation to fail on ICE findings)
python3 packaging/windows/winget.py --url-base https://github.com/<owner>/<repo>/releases/download/v<version>
```

WiX is installed once: `dotnet tool install --global wix --version 5.0.2` and `wix extension add --global WixToolset.Util.wixext/5.0.2`. Every script has `--dry-run`, which prints the steps and writes nothing, and runs on any system. The MSI and the zip carry the same files; the in-app updater installs the zip (it looks for `.sid-package`), so an MSI install updates itself in place like the zip does.

## Checked here

`python3 -m unittest discover -s packaging/windows/tests -v` (Python 3.9): version mapping, the icon and group-icon bytes, the VERSIONINFO blob (read back with a parser that follows Windows' alignment rules), the folder scan (dotfiles included), `Files.wxs` (well-formed, unique valid ids, an HKCU key path per component, a `RemoveFolder` per folder, nesting, escaping), the `wix` command line, a whole `build_msi.py` run against a stand-in `wix` (temporary folder, copy, checksums, failure and missing-tool paths), the signing hook with a fake module, the winget manifests (rendered and parsed with PyYAML), and `Sid.wxs`: it is well-formed, per-user, HKCU only, and its registry values equal the agreed layout (`tests/test_wxs.py`, `REGISTRY_LAYOUT`: the contract with `platform_windows::default_browser::register`). The element and attribute names of `Sid.wxs` were read against the WiX reference (docs.firegiant.com) one by one.

## Not checked, and why

- An actual `wix build`, `wix msi validate` (the ICE rules), an install, an upgrade and an uninstall: no WiX, no Windows.
- That Windows accepts the shortcut property `System.AppUserModel.ID` and groups the taskbar button with the jump list (the app sets the same ID at start).
- That `.sid-package` (a dotfile) lands in the install folder: the file is listed, but a name that begins with a dot is rare in an MSI. It is the first thing to look at after an install, because without it the in-app updater refuses the folder.
- PNG-compressed icon frames below 256 pixels (Vista and later read them; not tried).
- The signing and the zip of `brand_exe.py`. (Its resource update ran on Windows 11 on 2026-12-22, from `build.py`.)
- `CloseApplication` on a running Sid (helper processes share the name `SID.exe`) and Restart Manager behaviour in a silent install.
- Authenticode signing: `packaging/sign.py` (stream C) exists now and `sidwin_common.sign_files` calls its `sign_authenticode(paths) -> bool`; the variables it reads (`SID_WINDOWS_CERT_PFX_BASE64`, `SID_WINDOWS_CERT_PASSWORD`, or Trusted Signing) are listed in `docs/windows-linux.md`. No certificate has been tried: `signtool` itself never ran.
- ARM64: `-arch arm64` is passed through; no CEF ARM64 SDK was at hand.

## Manual checks for the owner's CI run (a clean Windows 10 or 11 machine)

1. After `brand_exe.py`: Explorer shows Sid's icon on `SID.exe`; Properties > Details says Product name Sid; a Sid window and its taskbar button show the icon.
2. `build_msi.py --strict-validation`: no ICE errors. Write down any warning the log shows.
3. Install the MSI by double click and with `msiexec /i SID-windows-x86_64.msi /qn`: no UAC prompt; `%LOCALAPPDATA%\Programs\Sid\SID.exe` and `.sid-package` exist; Start Menu has Sid and it starts Sid.
4. Settings > Apps > Default apps lists Sid; choose it for `.html` and `http`; links open in Sid. Compare `HKCU\Software\Clients\StartMenuInternet\Sid` with what the app's "Make default" writes (same values).
5. Settings > About > update, then Apps > Installed apps > Sid > Uninstall: the whole install folder is gone, `%LOCALAPPDATA%\SID` (profiles) is still there.
6. Install 0.1.0, then a 0.1.1 MSI over it: one Sid in Installed apps, the old product removed, the Start Menu entry still works.
7. `winget validate --manifest target\dist\<version>\winget`; then `winget settings --enable LocalManifestFiles` and `winget install --manifest target\dist\<version>\winget`.
8. With signing set up: `signtool verify /pa /v SID.exe SID.dll SID-windows-x86_64.msi`.

## Decisions taken where I could not ask

- **No `Files` element.** It is a WiX 5 feature and cannot make a per-user package pass ICE38 and ICE64 (WiX issue 9152 is open), so `build_msi.py` writes `Files.wxs` itself, one component per folder with an HKCU key path and a `RemoveFolder`.
- **WiX 5.0.2 with the Util extension** (`CloseApplication`, `RemoveFolderEx`): the element names were checked against the current WiX reference, but only 5.0.2 is pinned; a newer WiX was not tried.
- **No Repair, no Modify, no advertised shortcut:** a repair would put back the files the package knows, undoing the app's own updates.
- **`RemoveFolderEx` deletes the install folder** (files the app added after install are not known to the package) only when the stored path ends in `\Programs\Sid`. The data folder `%LOCALAPPDATA%\SID` is never touched.
- **File name without a version** (`SID-windows-x86_64.msi`), like the other archives; the version is in the folder name and in the property `SidFullVersion`. The ProductVersion drops a pre-release suffix; the ProductCode is derived from the full version and the architecture, so `winget.py` can write it without opening the MSI.
- **winget:** manifest version 1.10.0 (widely supported), identifier `Sid.Sid`, publisher `Sid`, license `Proprietary`, no URLs for the publisher or license (the repository may stay private and the winget pipeline checks every URL).
- **Publisher, manufacturer and copyright** use "Sid" and "Sid Authors", as the temporary `LICENSE` does.
- **Signing happens before zipping:** `brand_exe.py` signs `SID.exe` and `SID.dll`, then makes the zip. Other CEF files are left as they are; sign them too if SmartScreen complains.
- **ICE validation is advisory** unless `--strict-validation`.

## Open questions for the owner

The winget identifier, the publisher name, the copyright holder, whether the MSI should be offered to everyone or only for managed deployments, the code-signing certificate, and a public address for `PublisherUrl` and `LicenseUrl`.
