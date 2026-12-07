"""The host (which CEF platform this machine builds) and the versions of a CEF build (split out of build.py)."""

from __future__ import annotations

import json
import os
import platform
import re
import urllib.error
import urllib.request
from dataclasses import dataclass
from pathlib import Path
from typing import Optional, Tuple

from cefbuild_config import MANIFEST


# ---- The host: which CEF platform this machine builds ------------------------------------------

@dataclass(frozen=True)
class Host:
    os: str            # macos, windows, linux
    arch: str          # arm64, x64
    index_key: str     # the key in CEF's index.json
    sdk_dir: str       # the folder download-cef makes: cef_macos_aarch64
    arch_flag: str     # the flag of automate-git.py and make_distrib.py
    out_name: str      # the out/ folder CEF generates: Release_GN_arm64
    targets: Tuple[str, ...]


def host_for(system: str, machine: str) -> Host:
    """The CEF platform of an OS and a machine name (as platform.system() and platform.machine() say them)."""
    machine = machine.lower()
    arm = machine in ("arm64", "aarch64")
    if machine not in ("arm64", "aarch64", "x86_64", "amd64"):
        raise SystemExit(f"This machine type is not one CEF builds for: {machine}")
    if system == "Darwin":
        return Host("macos", "arm64" if arm else "x64", "macosarm64" if arm else "macosx64",
                    "cef_macos_aarch64" if arm else "cef_macos_x86_64", "--arm64-build" if arm else "--x64-build",
                    "Release_GN_arm64" if arm else "Release_GN_x64", ("cefclient",))
    if system == "Windows":
        return Host("windows", "arm64" if arm else "x64", "windowsarm64" if arm else "windows64",
                    "cef_windows_aarch64" if arm else "cef_windows_x86_64", "--arm64-build" if arm else "--x64-build",
                    "Release_GN_arm64" if arm else "Release_GN_x64", ("cefclient", "bootstrap", "bootstrapc"))
    if system == "Linux":
        return Host("linux", "arm64" if arm else "x64", "linuxarm64" if arm else "linux64",
                    "cef_linux_aarch64" if arm else "cef_linux_x86_64", "--arm64-build" if arm else "--x64-build",
                    "Release_GN_arm64" if arm else "Release_GN_x64", ("cefclient", "chrome_sandbox"))
    raise SystemExit(f"{system} is not a system CEF builds on.")


def current_host() -> Host:
    return host_for(platform.system(), platform.machine())


# ---- Versions: one place, the rest derived -----------------------------------------------------

CEF_VERSION_PATTERN = re.compile(r"^(\d+\.\d+\.\d+)\+g([0-9a-f]+)\+chromium-(\d+\.\d+\.(\d+)\.\d+)$")


@dataclass(frozen=True)
class Pins:
    """What a CEF build is made of. `cef_version` is the full string of CEF's builds."""
    cef_version: str

    def _match(self):
        found = CEF_VERSION_PATTERN.match(self.cef_version)
        if not found:
            raise SystemExit(f"Not a full CEF version (like 158.0.7+g8900448+chromium-158.0.8127.108): {self.cef_version}")
        return found

    @property
    def short(self) -> str:
        return self._match().group(1)

    @property
    def commit(self) -> str:
        return self._match().group(2)

    @property
    def chromium(self) -> str:
        return self._match().group(3)

    @property
    def branch(self) -> str:
        return self._match().group(4)

    def archive_name(self, host: Host) -> str:
        return f"cef_binary_{self.cef_version}_{host.index_key}_minimal.tar.bz2"


def manifest_value(key: str, path: Path = MANIFEST) -> str:
    """The quoted value of `key = "..."` in third_party/cef/manifest.toml."""
    for line in path.read_text().splitlines():
        found = re.match(rf'\s*{re.escape(key)}\s*=\s*"([^"]*)"', line)
        if found:
            return found.group(1)
    raise SystemExit(f"{path} has no {key}.")


def load_json_source(source: str) -> dict:
    """A JSON document from a file path or an http(s) address."""
    if os.path.isfile(source):
        return json.loads(Path(source).read_text())
    request = urllib.request.Request(source, headers={"User-Agent": "sid-cef-build/1"})
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)


def index_entry(index: dict, index_key: str, short_version: str) -> Optional[dict]:
    """The build of CEF `short_version` (158.0.7) for a platform in CEF's index, or None."""
    for version in index.get(index_key, {}).get("versions", []):
        if version.get("cef_version", "").startswith(short_version + "+"):
            return version
    return None


def pins_from_archive_names(install_root: Path, short_version: str) -> Optional[Pins]:
    """The full version, read from the archive.json of an SDK that is already installed (offline fallback)."""
    for archive_json in sorted(install_root.glob(f"{short_version}*/cef_*/archive.json")):
        try:
            name = json.loads(archive_json.read_text())["name"]
        except (OSError, ValueError, KeyError):
            continue
        found = re.match(r"^cef_binary_(.+?)_[a-z0-9]+_minimal\.tar\.bz2$", name)
        if found and CEF_VERSION_PATTERN.match(found.group(1)):
            return Pins(found.group(1))
    return None


def resolve_pins(cef_version: str, host: Host, index_source: str, install_root: Path, say=print) -> Pins:
    """The full version to build. A full string is taken as it is; a short one (158.0.7) is looked up in CEF's
    index, and, when the index cannot be read, in an SDK of that version that is already installed."""
    if CEF_VERSION_PATTERN.match(cef_version):
        return Pins(cef_version)
    short = cef_version.split("+")[0]
    if not re.match(r"^\d+\.\d+\.\d+$", short):
        raise SystemExit(f"Not a CEF version: {cef_version}")
    try:
        entry = index_entry(load_json_source(index_source), host.index_key, short)
        if entry is not None:
            return Pins(entry["cef_version"])
        say(f"CEF's index has no {short} build for {host.index_key}; looking for an installed copy.")
    except (OSError, ValueError, urllib.error.URLError) as error:
        say(f"Could not read the CEF index ({error}); looking for an installed copy.")
    known = pins_from_archive_names(install_root, short)
    if known is None:
        raise SystemExit(f"CEF {short} was not found in {index_source} or under {install_root}. Give the full version "
                         f"with --cef-version (like {short}+g<commit>+chromium-<version>).")
    return known
