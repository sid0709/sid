"""Architectures, artifact names, versions, release date and checksums of build_linux.py (split out of it)."""

from __future__ import annotations

import datetime
import hashlib
import os
import re
from pathlib import Path

from build_linux_config import ARCHITECTURES, EXTENSIONS, ROOT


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
