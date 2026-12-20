# Linux packaging: notes

Written 2026-12-06 on a Mac: nothing here has run on Linux. The first real build was to be the CI run of `.github/workflows/platform.yml`, which was removed on 2026-12-20 (see `docs/windows-linux.md`). What each package gets, the sandbox notes and the manual checks are in `docs/windows-linux.md`; this file keeps the decisions that are the owner's.

## What is here

| File | What it does |
|---|---|
| `build_linux.py` | `appimage`, `deb`, `rpm` and `flatpak` from `target/SID-linux` (what `python3 packaging/build.py` writes on Linux). Every mode has `--dry-run`; the tools are `appimagetool`, `nfpm`, `flatpak-builder` (on `PATH`, or `APPIMAGETOOL=`, `NFPM=`, `FLATPAK_BUILDER=` and the matching command-line options). Signs each package through `packaging/sign.py` (`sign_gpg`) when a key is set up. |
| `org.sid.browser.desktop`, `org.sid.browser.metainfo.xml` | The launcher and the AppStream data; the build rewrites the metainfo's `<releases>`. |
| `nfpm.yaml` | The deb and rpm template (a `string.Template`, filled by `build_linux.py`). |
| `scripts/` | `postinst`, `prerm`, `postrm`: `chrome-sandbox` mode 4755, the AppArmor profile, `x-www-browser` alternatives, desktop and icon caches. Never fail an install. |
| `apparmor/` | `sid` (installed by the deb and rpm) and `sid-appimage.example`. |
| `appimage/AppRun` | Sets `LD_LIBRARY_PATH`, starts `sid`. |
| `flatpak/` | The manifest (permissions listed with reasons) and the zypak launcher. |
| `install-user.sh` | Launcher and icons into `~/.local/share` for an unpacked tarball, no root. |
| `smoke.sh` | The CI's "does it start" check (under `xvfb-run`). |
| `tests/` | 87 unit tests (3 skip when `desktop-file-validate`, `appstreamcli` or `shellcheck` is missing); 8 of them are for `packaging/cross_check.py`. |

## Decisions taken where I could not ask

- **License field of the metainfo:** `LicenseRef-proprietary`, because the repository's `LICENSE` is a temporary proprietary one. Flathub and software centers read it; change it with the decision in `f:plat-opensource` (copyright holder, and whether to publish).
- **Homepage and bug tracker URLs:** a GitHub placeholder; the repository may stay private.
- **Developer name:** left out until the copyright holder is decided (Flathub asks for one).
- **Screenshots:** left out; AppStream needs absolute URLs of hosted pictures and nothing is hosted.
- **Content rating:** an empty `oars-1.1`; a browser can show anything, so a store may ask for more.
- **Maintainer address of the deb:** a placeholder mailbox in `build_linux.py`; set `SID_MAINTAINER`.
- **Default-browser alternatives at priority 20:** a package must not take the place of a browser someone already chose; `update-alternatives --config x-www-browser` picks Sid.
- **No `--no-sandbox`, anywhere.** An AppImage and a tarball on Ubuntu 24.04 need an AppArmor profile (`apparmor/sid-appimage.example`) or `kernel.apparmor_restrict_unprivileged_userns=0`.
- **Flatpak without `--device=all`:** a camera in web pages needs `flatpak override --user --device=all org.sid.browser` until a narrower way exists.

## Not checked

An actual `nfpm package`, `appimagetool`, `flatpak-builder` and zypak run, an install, an upgrade and a removal on Debian, Ubuntu, Fedora and openSUSE, the dependency names (the deb has alternatives for the `t64` renames of 2024; the rpm names sonames), the AppArmor profile on Ubuntu 24.04, the AppStream validation with a current `appstreamcli`, and the zsync update information of the AppImage.
