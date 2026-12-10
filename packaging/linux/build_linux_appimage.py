"""AppStream and desktop file rewriting and the AppImage's AppDir (split out of build_linux.py)."""

from __future__ import annotations

import os
import re
import shutil
from pathlib import Path
from xml.sax.saxutils import quoteattr

from build_linux_config import (
    APPIMAGE_ARCH, APPRUN_FILE, APP_ID, BINARY, DESKTOP_FILE, DESKTOP_ID, ICON_DIR, ICON_SIZES, METAINFO_FILE,
)
from build_linux_names import artifact_arch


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
