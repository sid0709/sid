#!/usr/bin/env python3
"""Builds Sid's Linux packages from the folder `python3 packaging/build.py` writes on Linux.

    python3 packaging/linux/build_linux.py appimage    SID-linux-<arch>.AppImage
    python3 packaging/linux/build_linux.py deb         SID-linux-<arch>.deb
    python3 packaging/linux/build_linux.py rpm         SID-linux-<arch>.rpm
    python3 packaging/linux/build_linux.py flatpak     SID-linux-<arch>.flatpak
    python3 packaging/linux/build_linux.py all         all four

The folder to package is target/SID-linux (the sid executable, libcef.so and the rest of the CEF
runtime, locales/, the CEF licence files and the .sid-package marker). The files are written to
target/dist/<version>/, the folder build.py puts the archives in; when that folder has a
SHA256SUMS, it is written again so that it lists the new files.

Tools, none of which this script downloads:
  appimage  appimagetool (on PATH, or APPIMAGETOOL=/path, or --appimagetool)
  deb, rpm  nfpm         (on PATH, or NFPM=/path, or --nfpm)
  flatpak   flatpak-builder and flatpak, with the Flathub remote configured
Signing: after each package, the GPG hook of packaging/sign.py (stream C) is called when that file
has one and its environment variables are set; an unsigned build is never an error.

`--dry-run` prints every step and every file it would write, and writes nothing; it works on any
system and without the tools or the folder to package.

Python 3.9 or newer, standard library only.
"""
from __future__ import annotations

import argparse
import datetime
import hashlib
import importlib.util
import json
import os
import platform
import re
import shutil
import stat
import subprocess
import sys
import tempfile
from pathlib import Path
from string import Template
from typing import NamedTuple
from xml.sax.saxutils import quoteattr

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]

APP_ID = "org.sid.browser"
DESKTOP_ID = f"{APP_ID}.desktop"
BINARY = "sid"
# Written into every Windows and Linux package; the in-app updater replaces only folders that carry it.
PACKAGE_MARKER = ".sid-package"
INSTALL_DIR = "/opt/sid"
REPOSITORY_URL = "https://github.com/sid0709/sid"
# A mailbox that cannot exist: nfpm needs "Name <address>" for a deb. The owner replaces it with
# SID_MAINTAINER (or here) when there is a real address.
DEFAULT_MAINTAINER = "Sid Authors <noreply@sid.invalid>"

DESKTOP_FILE = HERE / DESKTOP_ID
METAINFO_FILE = HERE / f"{APP_ID}.metainfo.xml"
NFPM_TEMPLATE = HERE / "nfpm.yaml"
APPRUN_FILE = HERE / "appimage" / "AppRun"
FLATPAK_DIR = HERE / "flatpak"
FLATPAK_MANIFEST = FLATPAK_DIR / f"{APP_ID}.yml"
FLATPAK_LAUNCHER = FLATPAK_DIR / "sid-launcher.sh"
APPARMOR_PROFILE = HERE / "apparmor" / "sid"
SCRIPTS_DIR = HERE / "scripts"
ICON_DIR = ROOT / "assets" / "icon"
# The sizes assets/icon has; hicolor wants these folders.
ICON_SIZES = (16, 32, 64, 128, 256, 512)

TARGETS = ("appimage", "deb", "rpm", "flatpak")
EXTENSIONS = {"appimage": "AppImage", "deb": "deb", "rpm": "rpm", "flatpak": "flatpak"}
# What a package folder must hold, or it is not Sid and the package would not start.
REQUIRED_FILES = (BINARY, "libcef.so", PACKAGE_MARKER)

# platform.machine() in lower case -> how packaging/build.py names the archives of that architecture.
ARCHITECTURES = {"x86_64": "x86_64", "amd64": "x86_64", "arm64": "arm64", "aarch64": "arm64"}
NFPM_ARCH = {"x86_64": "amd64", "arm64": "arm64"}
APPIMAGE_ARCH = {"x86_64": "x86_64", "arm64": "aarch64"}
FLATPAK_ARCH = {"x86_64": "x86_64", "arm64": "aarch64"}

FLATHUB_REPO = "https://flathub.org/repo/flathub.flatpakrepo"
FLATPAK_BRANCH = "stable"
# The names of the helper tools: the command, the environment variable that overrides it.
TOOLS = {"appimagetool": "APPIMAGETOOL", "nfpm": "NFPM", "flatpak-builder": "FLATPAK_BUILDER"}


# ---- The libraries Sid needs on the system ------------------------------------------------------


class Library(NamedTuple):
    deb: str
    rpm: str
    why: str
    required: bool = True


# One row for each shared library or tool the packages name as a dependency, with the reason.
# deb: a package name, or alternatives (Debian and Ubuntu renamed some library packages with a
# t64 suffix in 2024; the alternative keeps both spellings installable). rpm: a soname capability,
# which Fedora, RHEL and openSUSE all provide whatever their package names are. The first group is
# the list the stream's brief named; the second is what Google Chrome's own .deb depends on and
# Chromium therefore needs. Not tested on a real system.
LIBRARIES = (
    Library("libnss3", "libnss3.so()(64bit)", "Chromium's certificate store and TLS helpers (NSS)"),
    Library("libnspr4", "libnspr4.so()(64bit)", "NSS's portable runtime, which Chromium links"),
    Library("libatk1.0-0t64 | libatk1.0-0", "libatk-1.0.so.0()(64bit)", "the accessibility toolkit Chromium links"),
    Library("libatk-bridge2.0-0t64 | libatk-bridge2.0-0", "libatk-bridge-2.0.so.0()(64bit)",
            "the bridge from ATK to the screen reader's AT-SPI"),
    Library("libcups2t64 | libcups2", "libcups.so.2()(64bit)", "printing: Chromium links the CUPS client"),
    Library("libdrm2", "libdrm.so.2()(64bit)", "direct rendering: the GPU process"),
    Library("libgbm1", "libgbm.so.1()(64bit)", "buffer allocation for the GPU process"),
    Library("libxkbcommon0", "libxkbcommon.so.0()(64bit)", "keyboard layouts: GPUI and Chromium"),
    Library("libxkbcommon-x11-0", "libxkbcommon-x11.so.0()(64bit)", "keyboard layouts under X11: GPUI"),
    Library("libasound2t64 | libasound2", "libasound.so.2()(64bit)", "audio output: Chromium and GPUI"),
    Library("libvulkan1", "libvulkan.so.1()(64bit)", "GPUI's renderer and Chromium's ANGLE use the Vulkan loader"),
    Library("libwayland-client0", "libwayland-client.so.0()(64bit)", "windows under Wayland: GPUI"),
    Library("libxcb1", "libxcb.so.1()(64bit)", "windows under X11: GPUI and Chromium"),
    Library("libfontconfig1", "libfontconfig.so.1()(64bit)", "finding fonts: GPUI's text and Chromium"),
    Library("libx11-6", "libX11.so.6()(64bit)", "X11 client library: Chromium"),
    Library("libxcomposite1", "libXcomposite.so.1()(64bit)", "X11 composite extension: Chromium"),
    Library("libxdamage1", "libXdamage.so.1()(64bit)", "X11 damage extension: Chromium"),
    Library("libxext6", "libXext.so.6()(64bit)", "X11 extensions: Chromium"),
    Library("libxfixes3", "libXfixes.so.3()(64bit)", "X11 fixes extension: Chromium"),
    Library("libxrandr2", "libXrandr.so.2()(64bit)", "X11 screen configuration: Chromium"),
    Library("libpango-1.0-0", "libpango-1.0.so.0()(64bit)", "text layout: Chromium"),
    Library("libcairo2", "libcairo.so.2()(64bit)", "2D drawing: Chromium"),
    Library("libglib2.0-0t64 | libglib2.0-0", "libglib-2.0.so.0()(64bit)", "GLib: Chromium"),
    Library("libdbus-1-3", "libdbus-1.so.3()(64bit)", "D-Bus: Chromium (notifications, power, media keys)"),
    Library("libudev1", "libudev.so.1()(64bit)", "device events: Chromium"),
    Library("xdg-utils", "xdg-utils", "xdg-settings, xdg-mime and xdg-open: default browser, opening links"),
    Library("libgtk-3-0t64 | libgtk-3-0", "libgtk-3.so.0()(64bit)",
            "Chromium's native file dialogs and theme (loaded when present)", required=False),
    Library("fonts-liberation", "liberation-fonts", "metric-compatible Arial, Times and Courier for web pages",
            required=False),
    Library("ca-certificates", "ca-certificates", "the system's root certificates for Sid's own requests",
            required=False),
    Library("libssl3t64 | libssl3", "libssl.so.3()(64bit)", "OpenSSL, when a part of Sid links it", required=False),
)
# Only the deb provides this virtual package: other packages ask for a "www-browser".
DEB_PROVIDES = ("www-browser",)


def dependencies(kind: str, *, required: bool) -> list[str]:
    """The deb or rpm dependency strings of the required (Depends) or optional (Recommends) rows."""
    if kind not in ("deb", "rpm"):
        raise ValueError(f"No dependencies for {kind!r}.")
    return [getattr(library, kind) for library in LIBRARIES if library.required == required]


# ---- Names and versions ------------------------------------------------------------------------


def target_dir() -> Path:
    """Cargo's target folder, where packaging/build.py puts SID-linux and dist/."""
    configured = os.environ.get("CARGO_TARGET_DIR")
    return Path(configured) if configured else ROOT / "target"


def artifact_arch(name: str) -> str:
    """x86_64 or arm64, from a name the user or the host gave (amd64, aarch64 ...)."""
    try:
        return ARCHITECTURES[name.strip().lower()]
    except KeyError:
        raise ValueError(f"Unsupported architecture {name!r}: use x86_64 or arm64.") from None


def artifact_name(target: str, arch: str) -> str:
    """SID-linux-x86_64.AppImage, SID-linux-arm64.deb ...: the names packaging/build.py gives archives."""
    return f"SID-linux-{artifact_arch(arch)}.{EXTENSIONS[target]}"


def workspace_version(cargo_toml: str) -> str:
    """The version in the [workspace.package] table of the workspace manifest."""
    section = re.search(r"^\[workspace\.package\][ \t]*$(.*?)(?=^\[|\Z)", cargo_toml, re.MULTILINE | re.DOTALL)
    if section is None:
        raise ValueError("Cargo.toml has no [workspace.package] table.")
    version = re.search(r'^version\s*=\s*"([^"]+)"', section.group(1), re.MULTILINE)
    if version is None:
        raise ValueError("[workspace.package] has no version.")
    return version.group(1)


def read_workspace_version() -> str:
    return workspace_version((ROOT / "Cargo.toml").read_text(encoding="utf-8"))


def check_version(version: str) -> str:
    """The version, when it is major.minor.patch with an optional -prerelease or +build suffix."""
    if not re.fullmatch(r"\d+\.\d+\.\d+(?:[-+][0-9A-Za-z.+-]+)?", version.strip()):
        raise ValueError(f"The version {version!r} is not major.minor.patch.")
    return version.strip()


def release_date(environment=None) -> str:
    """The date a release is stamped with: SOURCE_DATE_EPOCH when set (a reproducible build), else today (UTC)."""
    environment = os.environ if environment is None else environment
    epoch = environment.get("SOURCE_DATE_EPOCH", "").strip()
    if epoch.isdigit():
        moment = datetime.datetime.fromtimestamp(int(epoch), datetime.timezone.utc)
    else:
        moment = datetime.datetime.now(datetime.timezone.utc)
    return moment.date().isoformat()


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as file:
        for chunk in iter(lambda: file.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def _load_build_module():
    """packaging/build.py as a module, or None. Loaded by path: `import build` could find another one."""
    path = ROOT / "packaging" / "build.py"
    try:
        spec = importlib.util.spec_from_file_location("sid_packaging_build", path)
        if spec is None or spec.loader is None:
            return None
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module
    except Exception:  # a broken or missing build.py must not stop a Linux package
        return None


def write_checksums(folder: Path) -> None:
    """Rewrites SHA256SUMS for every file in the folder, as packaging/build.py does.

    A signature made for the old checksums no longer fits, so SHA256SUMS.sig is removed: sign again.
    """
    module = _load_build_module()
    writer = getattr(module, "write_checksums", None)
    if callable(writer):
        writer(folder)
        return
    lines = [
        f"{sha256(archive)}  {archive.name}"
        for archive in sorted(folder.iterdir())
        if archive.is_file() and archive.name not in ("SHA256SUMS", "SHA256SUMS.sig")
    ]
    (folder / "SHA256SUMS").write_text("\n".join(lines) + "\n")
    (folder / "SHA256SUMS.sig").unlink(missing_ok=True)


# ---- Signing (stream C's packaging/sign.py) ----------------------------------------------------

# The function of packaging/sign.py that makes GPG detached signatures for Linux files. It is called
# with a list of paths, decides from its own environment variables whether there is a key to sign
# with, and says whether it signed. Change this name when C's function has another one.
SIGN_FUNCTION = "sign_gpg"


def load_sign_module():
    """packaging/sign.py as a module, or None when it is not there."""
    path = ROOT / "packaging" / "sign.py"
    if not path.is_file():
        return None
    spec = importlib.util.spec_from_file_location("sid_packaging_sign", path)
    if spec is None or spec.loader is None:
        return None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def sign_files(paths: list[Path], module=None) -> str:
    """Signs the files with the GPG hook of packaging/sign.py and says what happened.

    An unsigned build is never an error: without the hook, or without a key, this only says so.
    The result is one line to print.
    """
    if module is None:
        try:
            module = load_sign_module()
        except Exception as error:  # a broken sign.py must not stop an unsigned build
            return f"not signed: packaging/sign.py could not be loaded ({error})"
    if module is None:
        return "not signed: packaging/sign.py does not exist yet"
    hook = getattr(module, SIGN_FUNCTION, None)
    if not callable(hook):
        return f"not signed: packaging/sign.py has no {SIGN_FUNCTION}() function"
    signed = hook([str(path) for path in paths])
    return "signed" if signed else "not signed: no GPG key is set up (see docs/windows-linux.md)"


# ---- The folder to package ---------------------------------------------------------------------


class PackagedFile(NamedTuple):
    relative: str  # with slashes, inside the folder
    mode: int


def mode_for(relative: str) -> int:
    """The permissions a file has in the deb and rpm: fixed here, so that they never depend on the checkout."""
    name = relative.rsplit("/", 1)[-1]
    if name == "chrome-sandbox":
        return 0o4755  # Chromium's setuid sandbox helper: root-owned, set-user-ID
    if name == BINARY or name.endswith(".so") or ".so." in name:
        return 0o755
    return 0o644


def check_source(source: Path) -> list[str]:
    """What is wrong with the folder to package, as sentences; an empty list means it can be packaged."""
    if not source.is_dir():
        return [f"{source} does not exist: run `python3 packaging/build.py` on Linux first."]
    return [f"{source} has no {name}." for name in REQUIRED_FILES if not (source / name).exists()]


def source_warnings(source: Path, version: str) -> list[str]:
    """Things worth saying that do not stop a build."""
    warnings = []
    marker = source / PACKAGE_MARKER
    if marker.is_file() and marker.read_text(encoding="utf-8", errors="replace").strip() != version:
        warnings.append(f"{marker} says {marker.read_text().strip()!r} but the packages are for {version}.")
    if not (source / "locales").is_dir():
        warnings.append(f"{source} has no locales/ folder: pages and menus fall back to English.")
    if not (source / "chrome-sandbox").is_file():
        warnings.append(
            f"{source} has no chrome-sandbox: the deb and rpm rely on the user-namespace sandbox only."
        )
    return warnings


def source_files(source: Path) -> list[PackagedFile]:
    """Every file of the folder to package, with the mode it gets in a deb or rpm."""
    found = sorted(path for path in source.rglob("*") if path.is_file())
    return [PackagedFile(path.relative_to(source).as_posix(), mode_for(path.relative_to(source).as_posix()))
            for path in found]


# ---- AppStream and desktop files ---------------------------------------------------------------

_RELEASES = re.compile(r"^[ \t]*<releases>.*?</releases>", re.DOTALL | re.MULTILINE)


def rewrite_releases(text: str, version: str, date: str) -> str:
    """The metainfo with its <releases> block naming this build (a version with a suffix is a development release)."""
    attributes = f"version={quoteattr(version)} date={quoteattr(date)}"
    if "-" in version:
        attributes += ' type="development"'
    block = f"  <releases>\n    <release {attributes}/>\n  </releases>"
    rewritten, count = _RELEASES.subn(lambda _match: block, text)
    if count != 1:
        raise ValueError("The metainfo must have exactly one <releases> element.")
    return rewritten


def appimage_desktop_entry(text: str, version: str) -> str:
    """The desktop file an AppImage carries: no TryExec (it names a command the AppImage does not put on
    PATH), and the AppImage version after Icon=, which tools such as AppImageLauncher read."""
    lines = []
    inserted = False
    for line in text.splitlines():
        if line.startswith("TryExec="):
            continue
        lines.append(line)
        if line.startswith("Icon=") and not inserted:
            lines.append(f"X-AppImage-Version={version}")
            inserted = True
    if not inserted:
        raise ValueError("The desktop file has no Icon= line.")
    return "\n".join(lines) + "\n"


# ---- AppImage ----------------------------------------------------------------------------------


def stage_appdir(source: Path, appdir: Path, *, version: str, date: str, icon_dir: Path = ICON_DIR,
                 desktop: Path = DESKTOP_FILE, metainfo: Path = METAINFO_FILE,
                 apprun: Path = APPRUN_FILE) -> list[str]:
    """Builds the AppDir appimagetool turns into the AppImage; returns what it made, as paths inside it.

    The application folder goes to usr/lib/sid, usr/bin/sid points at it, and the desktop file, icons
    and metainfo sit where an installed package would put them (usr/share) and, as appimagetool wants,
    the desktop file and the 256-pixel icon sit at the root too. chrome-sandbox is left out: an
    AppImage is mounted without set-user-ID, so Chromium's user-namespace sandbox is the only one it
    can use, and a helper that is not set-user-ID would only turn its message into a confusing one.
    """
    if appdir.exists():
        raise FileExistsError(f"{appdir} exists.")
    made = []
    application = appdir / "usr" / "lib" / "sid"
    shutil.copytree(source, application, symlinks=True, ignore=shutil.ignore_patterns("chrome-sandbox"))
    made.append("usr/lib/sid")
    (appdir / "usr" / "bin").mkdir(parents=True)
    (appdir / "usr" / "bin" / BINARY).symlink_to(f"../lib/sid/{BINARY}")
    made.append(f"usr/bin/{BINARY}")
    shutil.copy2(apprun, appdir / "AppRun")
    (appdir / "AppRun").chmod(0o755)
    made.append("AppRun")
    entry = appimage_desktop_entry(desktop.read_text(encoding="utf-8"), version)
    for destination in (appdir / DESKTOP_ID, appdir / "usr" / "share" / "applications" / DESKTOP_ID):
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_text(entry, encoding="utf-8")
    made += [DESKTOP_ID, f"usr/share/applications/{DESKTOP_ID}"]
    for size in ICON_SIZES:
        icon = icon_dir / f"AppIcon-{size}.png"
        destination = appdir / "usr" / "share" / "icons" / "hicolor" / f"{size}x{size}" / "apps" / f"{APP_ID}.png"
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(icon, destination)
        made.append(destination.relative_to(appdir).as_posix())
    shutil.copy2(icon_dir / "AppIcon-256.png", appdir / f"{APP_ID}.png")
    (appdir / ".DirIcon").symlink_to(f"{APP_ID}.png")
    made += [f"{APP_ID}.png", ".DirIcon"]
    destination = appdir / "usr" / "share" / "metainfo" / f"{APP_ID}.metainfo.xml"
    destination.parent.mkdir(parents=True)
    destination.write_text(rewrite_releases(metainfo.read_text(encoding="utf-8"), version, date), encoding="utf-8")
    made.append(destination.relative_to(appdir).as_posix())
    return made


def appimagetool_command(tool: str, appdir: Path, output: Path, *, appstream: bool = True) -> list[str]:
    command = [tool]
    if not appstream:
        command.append("--no-appstream")
    return [*command, str(appdir), str(output)]


def appimagetool_environment(arch: str, base=None) -> dict[str, str]:
    """ARCH tells appimagetool what the AppImage is for; APPIMAGE_EXTRACT_AND_RUN lets the tool itself, an
    AppImage, start on machines without FUSE (a CI container)."""
    environment = dict(os.environ if base is None else base)
    environment["ARCH"] = APPIMAGE_ARCH[artifact_arch(arch)]
    environment["APPIMAGE_EXTRACT_AND_RUN"] = "1"
    return environment


# ---- deb and rpm (nfpm) ------------------------------------------------------------------------


def yaml_text(value: str) -> str:
    """A YAML double-quoted string: JSON's escapes are YAML's."""
    return json.dumps(value, ensure_ascii=False)


def yaml_list(key: str, values: list[str] | tuple[str, ...]) -> str:
    """A top-level block sequence, or nothing when there is nothing to list."""
    if not values:
        return ""
    return key + ":\n" + "\n".join(f"  - {yaml_text(value)}" for value in values)


def _entry(src: str, dst: str, mode: int | None = None, kind: str | None = None) -> list[str]:
    lines = [f"  - src: {yaml_text(src)}", f"    dst: {yaml_text(dst)}"]
    if kind:
        lines.append(f"    type: {kind}")
    if mode is not None:
        lines += ["    file_info:", f"      mode: 0{mode:o}", "      owner: root", "      group: root"]
    return lines


def nfpm_contents(source: Path, files: list[PackagedFile], *, desktop: Path = DESKTOP_FILE,
                  metainfo: Path, profile: Path = APPARMOR_PROFILE, icon_dir: Path = ICON_DIR) -> list[str]:
    """The `contents:` entries: the application folder file by file (so that chrome-sandbox can carry its own
    mode), the symlink on PATH, the desktop file, icons, metainfo and the AppArmor profile that postinst
    copies where AppArmor 4 exists."""
    lines: list[str] = []
    for packaged in files:
        lines += _entry(str(source / packaged.relative), f"{INSTALL_DIR}/{packaged.relative}", packaged.mode)
    lines += _entry(f"{INSTALL_DIR}/{BINARY}", f"/usr/bin/{BINARY}", kind="symlink")
    lines += _entry(str(desktop), f"/usr/share/applications/{DESKTOP_ID}", 0o644)
    for size in ICON_SIZES:
        lines += _entry(str(icon_dir / f"AppIcon-{size}.png"),
                        f"/usr/share/icons/hicolor/{size}x{size}/apps/{APP_ID}.png", 0o644)
    lines += _entry(str(metainfo), f"/usr/share/metainfo/{APP_ID}.metainfo.xml", 0o644)
    lines += _entry(str(profile), "/usr/share/sid-browser/apparmor/sid", 0o644)
    return lines


def render_nfpm(fmt: str, *, version: str, arch: str, contents: list[str], template: str | None = None,
                maintainer: str | None = None, scripts_dir: Path = SCRIPTS_DIR) -> str:
    """The nfpm.yaml for one format. nFPM has no template language of its own, so this fills the $-placeholders
    of packaging/linux/nfpm.yaml; a placeholder left without a value is an error."""
    if fmt not in ("deb", "rpm"):
        raise ValueError(f"nfpm builds deb and rpm, not {fmt!r}.")
    text = NFPM_TEMPLATE.read_text(encoding="utf-8") if template is None else template
    values = {
        "arch": NFPM_ARCH[artifact_arch(arch)],
        "version": yaml_text(check_version(version)),
        "release": yaml_text("1"),
        "maintainer": yaml_text(maintainer or os.environ.get("SID_MAINTAINER") or DEFAULT_MAINTAINER),
        "homepage": yaml_text(REPOSITORY_URL),
        "license": yaml_text("Proprietary"),
        "depends": yaml_list("depends", dependencies(fmt, required=True)),
        "recommends": yaml_list("recommends", dependencies(fmt, required=False)),
        "provides": yaml_list("provides", DEB_PROVIDES if fmt == "deb" else ()),
        "contents": "\n".join(contents),
        "postinstall": yaml_text(str(scripts_dir / "postinst.sh")),
        "preremove": yaml_text(str(scripts_dir / "prerm.sh")),
        "postremove": yaml_text(str(scripts_dir / "postrm.sh")),
    }
    return Template(text).substitute(values)


def nfpm_command(tool: str, fmt: str, config: Path, output: Path) -> list[str]:
    return [tool, "package", "--packager", fmt, "--config", str(config), "--target", str(output)]


# ---- Flatpak -----------------------------------------------------------------------------------

_PATH_LINE = re.compile(r"^(?P<indent>\s*(?:-\s+)?path:\s*)(?P<value>\S.*?)\s*$")


def render_flatpak_manifest(text: str, manifest_dir: Path, source: Path, *,
                            copied=("sid-launcher.sh", f"{APP_ID}.metainfo.xml")) -> str:
    """The manifest for a build somewhere else than packaging/linux/flatpak: every `path:` becomes absolute
    (they are written relative to the manifest), the application folder becomes `source`, and the
    files named in `copied` (the launcher, and the metainfo with this build's release) are taken from the
    folder the new manifest is written to."""
    lines = []
    for line in text.splitlines():
        match = _PATH_LINE.match(line)
        if match is None:
            lines.append(line)
            continue
        value = match.group("value").strip("'\"")
        name = value.rstrip("/").rsplit("/", 1)[-1]
        if value.rstrip("/").endswith("target/SID-linux"):
            replacement = str(source)
        elif name in copied:
            replacement = name
        else:
            replacement = str((manifest_dir / value).resolve())
        lines.append(f"{match.group('indent')}{yaml_text(replacement)}")
    return "\n".join(lines) + "\n"


def flatpak_builder_command(tool: str, manifest: Path, build_dir: Path, repo: Path, arch: str) -> list[str]:
    return [tool, "--force-clean", "--user", "--disable-rofiles-fuse", "--install-deps-from=flathub",
            f"--arch={FLATPAK_ARCH[artifact_arch(arch)]}", f"--default-branch={FLATPAK_BRANCH}",
            f"--repo={repo}", str(build_dir), str(manifest)]


def flatpak_bundle_command(flatpak: str, repo: Path, output: Path, arch: str) -> list[str]:
    return [flatpak, "build-bundle", f"--arch={FLATPAK_ARCH[artifact_arch(arch)]}",
            f"--runtime-repo={FLATHUB_REPO}", str(repo), str(output), APP_ID, FLATPAK_BRANCH]


# ---- Plans and builds --------------------------------------------------------------------------


def find_tool(command: str, override: str | None = None, environment=None) -> str:
    """The tool's command: the argument, else its environment variable, else the plain name."""
    environment = os.environ if environment is None else environment
    return override or environment.get(TOOLS[command], "") or command


def install_hint(command: str) -> str:
    hints = {
        "appimagetool": "Download appimagetool-<arch>.AppImage from https://github.com/AppImage/appimagetool/releases,"
                        " make it executable and put it on PATH (or set APPIMAGETOOL).",
        "nfpm": "Install nfpm from https://github.com/goreleaser/nfpm/releases (or set NFPM).",
        "flatpak-builder": "Install flatpak and flatpak-builder from your distribution and add the Flathub remote:"
                           " flatpak remote-add --if-not-exists --user flathub " + FLATHUB_REPO,
    }
    return hints.get(command, command)


def require_tool(command: str, tool: str) -> str:
    resolved = shutil.which(tool)
    if resolved is None:
        raise SystemExit(f"{tool} was not found. {install_hint(command)}")
    return resolved


def plan(target: str, *, source: Path, version: str, arch: str, output_dir: Path, sign: bool,
         tools: dict[str, str] | None = None, appstream: bool = True) -> list[str]:
    """What building one target does, as lines to print (the whole of --dry-run). Writes nothing."""
    tools = tools or {}
    name = artifact_name(target, arch)
    output = output_dir / name
    files = source_files(source) if source.is_dir() else []
    count = f"{len(files)} files" if files else "folder not present here"
    lines = [f"== {target}: {output}", f"   from {source} ({count}), version {version}, for {artifact_arch(arch)}"]
    if target == "appimage":
        tool = find_tool("appimagetool", tools.get("appimagetool"))
        arch_name = APPIMAGE_ARCH[artifact_arch(arch)]
        lines += [
            f"   stage a temporary AppDir: usr/lib/sid (the folder without chrome-sandbox), usr/bin/{BINARY},"
            f" AppRun, {DESKTOP_ID}, icons {', '.join(str(size) for size in ICON_SIZES)}, the metainfo with its release",
            "   " + " ".join(f"{key}={value}" for key, value in
                             (("ARCH", arch_name), ("APPIMAGE_EXTRACT_AND_RUN", "1")))
            + " " + " ".join(appimagetool_command(tool, Path("<AppDir>"), Path(f"<temp>/{name}"), appstream=appstream)),
        ]
    elif target in ("deb", "rpm"):
        tool = find_tool("nfpm", tools.get("nfpm"))
        lines += [
            f"   fill {NFPM_TEMPLATE.name} into a temporary nfpm.yaml: {len(files) or 'all'} files under {INSTALL_DIR},"
            f" /usr/bin/{BINARY} -> {INSTALL_DIR}/{BINARY}, the desktop file, icons, metainfo and AppArmor profile;"
            f" chrome-sandbox mode 04755 root:root",
            f"   {len(dependencies(target, required=True))} dependencies,"
            f" {len(dependencies(target, required=False))} recommends",
            "   " + " ".join(nfpm_command(tool, target, Path("<temp>/nfpm.yaml"), Path(f"<temp>/{name}"))),
        ]
    elif target == "flatpak":
        builder = find_tool("flatpak-builder", tools.get("flatpak-builder"))
        lines += [
            f"   copy the manifest ({FLATPAK_MANIFEST.name}), the launcher and a metainfo with its release to a"
            " temporary folder; `path:` entries become absolute",
            "   " + " ".join(flatpak_builder_command(builder, Path(f"<temp>/{FLATPAK_MANIFEST.name}"),
                                                      Path("<temp>/build"), Path("<temp>/repo"), arch)),
            "   " + " ".join(flatpak_bundle_command("flatpak", Path("<temp>/repo"), Path(f"<temp>/{name}"), arch)),
        ]
    else:
        raise ValueError(f"Unknown target {target!r}.")
    if sign:
        lines.append(f"   sign {name} with packaging/sign.py ({SIGN_FUNCTION}) when it is set up")
    lines.append(f"   copy it to {output_dir}; rewrite {output_dir / 'SHA256SUMS'} when that file exists")
    return lines


def finish(artifact: Path, output_dir: Path, *, sign: bool) -> Path:
    """Moves a built package to the output folder, signs it, and refreshes SHA256SUMS when there is one."""
    output_dir.mkdir(parents=True, exist_ok=True)
    destination = output_dir / artifact.name
    if destination.exists():
        destination.unlink()
    shutil.move(str(artifact), str(destination))
    if sign:
        print(f"{destination.name}: {sign_files([destination])}")
    if (output_dir / "SHA256SUMS").is_file():
        write_checksums(output_dir)
    return destination


def build_appimage(*, source: Path, version: str, arch: str, output_dir: Path, tool: str, sign: bool,
                   appstream: bool) -> Path:
    tool = require_tool("appimagetool", tool)
    with tempfile.TemporaryDirectory(prefix="sid-appimage-") as work:
        appdir = Path(work) / "Sid.AppDir"
        stage_appdir(source, appdir, version=version, date=release_date())
        output = Path(work) / artifact_name("appimage", arch)
        subprocess.run(appimagetool_command(tool, appdir, output, appstream=appstream),
                       check=True, env=appimagetool_environment(arch))
        output.chmod(output.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
        return finish(output, output_dir, sign=sign)


def build_nfpm(fmt: str, *, source: Path, version: str, arch: str, output_dir: Path, tool: str,
               sign: bool) -> Path:
    tool = require_tool("nfpm", tool)
    with tempfile.TemporaryDirectory(prefix=f"sid-{fmt}-") as work:
        metainfo = Path(work) / f"{APP_ID}.metainfo.xml"
        metainfo.write_text(rewrite_releases(METAINFO_FILE.read_text(encoding="utf-8"), version, release_date()),
                            encoding="utf-8")
        contents = nfpm_contents(source.resolve(), source_files(source), metainfo=metainfo)
        config = Path(work) / "nfpm.yaml"
        config.write_text(render_nfpm(fmt, version=version, arch=arch, contents=contents), encoding="utf-8")
        output = Path(work) / artifact_name(fmt, arch)
        subprocess.run(nfpm_command(tool, fmt, config, output), check=True)
        return finish(output, output_dir, sign=sign)


def build_flatpak(*, source: Path, version: str, arch: str, output_dir: Path, tool: str, sign: bool) -> Path:
    builder = require_tool("flatpak-builder", tool)
    flatpak = require_tool("flatpak-builder", "flatpak")
    with tempfile.TemporaryDirectory(prefix="sid-flatpak-") as work:
        folder = Path(work)
        shutil.copy2(FLATPAK_LAUNCHER, folder / FLATPAK_LAUNCHER.name)
        (folder / f"{APP_ID}.metainfo.xml").write_text(
            rewrite_releases(METAINFO_FILE.read_text(encoding="utf-8"), version, release_date()), encoding="utf-8")
        manifest = folder / FLATPAK_MANIFEST.name
        manifest.write_text(render_flatpak_manifest(
            FLATPAK_MANIFEST.read_text(encoding="utf-8"), FLATPAK_DIR, source.resolve()), encoding="utf-8")
        repo = folder / "repo"
        subprocess.run(flatpak_builder_command(builder, manifest, folder / "build", repo, arch), check=True)
        output = folder / artifact_name("flatpak", arch)
        subprocess.run(flatpak_bundle_command(flatpak, repo, output, arch), check=True)
        return finish(output, output_dir, sign=sign)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("target", choices=[*TARGETS, "all"], help="what to build")
    parser.add_argument("--source", type=Path, help="the folder to package (default: target/SID-linux)")
    parser.add_argument("--version", help="the release version (default: the workspace version)")
    parser.add_argument("--arch", help="x86_64 or arm64 (default: this machine's)")
    parser.add_argument("--output-dir", type=Path, help="where the packages go (default: target/dist/<version>)")
    parser.add_argument("--dry-run", action="store_true", help="print what would be done and write nothing")
    parser.add_argument("--no-sign", action="store_true", help="do not call the signing hook, whatever is set up")
    parser.add_argument("--appimagetool", help="the appimagetool command (default: $APPIMAGETOOL or appimagetool)")
    parser.add_argument("--nfpm", help="the nfpm command (default: $NFPM or nfpm)")
    parser.add_argument("--flatpak-builder", help="the flatpak-builder command (default: $FLATPAK_BUILDER or flatpak-builder)")
    parser.add_argument("--no-appstream", action="store_true",
                        help="let appimagetool skip its AppStream validation (it needs appstreamcli)")
    args = parser.parse_args(argv)

    try:
        version = check_version(args.version or read_workspace_version())
        arch = artifact_arch(args.arch or platform.machine())
    except ValueError as error:
        parser.error(str(error))
    source = (args.source or target_dir() / "SID-linux").resolve()
    output_dir = (args.output_dir or target_dir() / "dist" / version).resolve()
    targets = TARGETS if args.target == "all" else (args.target,)
    tools = {"appimagetool": args.appimagetool, "nfpm": args.nfpm, "flatpak-builder": args.flatpak_builder}
    sign = not args.no_sign
    if args.dry_run:
        for target in targets:
            print("\n".join(plan(target, source=source, version=version, arch=arch, output_dir=output_dir, sign=sign,
                                 tools=tools, appstream=not args.no_appstream)))
        return 0
    problems = check_source(source)
    if problems:
        raise SystemExit("\n".join(problems))
    for warning in source_warnings(source, version):
        print(f"warning: {warning}", file=sys.stderr)
    for target in targets:
        if target == "appimage":
            destination = build_appimage(source=source, version=version, arch=arch, output_dir=output_dir,
                                         tool=find_tool("appimagetool", tools["appimagetool"]), sign=sign,
                                         appstream=not args.no_appstream)
        elif target == "flatpak":
            destination = build_flatpak(source=source, version=version, arch=arch, output_dir=output_dir,
                                        tool=find_tool("flatpak-builder", tools["flatpak-builder"]), sign=sign)
        else:
            destination = build_nfpm(target, source=source, version=version, arch=arch, output_dir=output_dir,
                                     tool=find_tool("nfpm", tools["nfpm"]), sign=sign)
        print(destination)
    return 0


if __name__ == "__main__":
    sys.exit(main())
