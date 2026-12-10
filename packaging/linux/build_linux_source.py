"""The folder to package: its files, their modes and what is wrong with it (split out of build_linux.py)."""

from __future__ import annotations

from pathlib import Path
from typing import NamedTuple

from build_linux_config import BINARY, PACKAGE_MARKER, REQUIRED_FILES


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
