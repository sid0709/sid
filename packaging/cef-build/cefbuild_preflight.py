"""The checks before hours are spent (split out of build.py)."""

from __future__ import annotations

import base64
import os
import platform
import shutil
import subprocess
import sys
import tempfile
import urllib.error
import urllib.request
from dataclasses import dataclass
from pathlib import Path
from typing import Dict, List, Optional, Tuple

from cefbuild_config import CHROMIUM_TEXT_URL, FALLBACK_MIN_SDK, FALLBACK_OFFICIAL_SDK, GIB
from cefbuild_host import Host
from cefbuild_system import parse_gni_string, parse_xcode_version, run_capture, system_memory, version_tuple
from cefbuild_context import Context


# ---- Preflight ---------------------------------------------------------------------------------

@dataclass
class Check:
    level: str    # ok, warn, fail, info
    text: str
    advice: str = ""


def disk_need_gib(profile: str, host: Host, continuing: bool) -> int:
    if host.os != "macos":
        return 100 if profile == "fast" else 120
    base = 150 if profile == "official" else 110
    return base


def preflight_checks(ctx: Context, offline: bool = False) -> List[Check]:
    """The things that must be true before hours are spent. Pure of side effects except for reading the system."""
    options, host = ctx.options, ctx.host
    checks: List[Check] = []

    def add(level: str, text: str, advice: str = "") -> None:
        checks.append(Check(level, text, advice))

    if host.os == "macos":
        add("ok" if host.arch == "arm64" else "info", f"macOS {platform.mac_ver()[0]} on {platform.machine()}")
        xcode_text = run_capture(["xcodebuild", "-version"])
        xcode, build = parse_xcode_version(xcode_text)
        if not xcode:
            add("fail", "Xcode is not installed or not selected", "Install Xcode, run it once, then: sudo xcode-select -s /Applications/Xcode.app")
        else:
            sdk = run_capture(["xcrun", "--sdk", "macosx", "--show-sdk-version"])
            minimum, official, where = mac_sdk_requirements(ctx.pins.chromium, ctx.src, offline)
            selected = run_capture(["xcode-select", "-p"]) or "?"
            detail = (f"Xcode {xcode} ({build}) at {selected}, macOS SDK {sdk or '?'}; "
                      f"Chromium {ctx.pins.chromium} needs SDK {minimum} or newer ({where})")
            if sdk and version_tuple(sdk) < version_tuple(minimum):
                add("fail", detail, f"Update Xcode: Chromium {ctx.pins.chromium} does not build with an SDK older than {minimum}.")
            else:
                add("ok", detail)
                if sdk and version_tuple(sdk) > version_tuple(official):
                    add("info", f"Chromium's bots use SDK {official}; yours is newer, which usually builds (warnings are not errors here)")
            if not compiler_works():
                add("fail", "The Xcode compiler does not run", "Accept the license once: sudo xcodebuild -license accept")
        if shutil.which("caffeinate"):
            add("ok", "caffeinate is there: the Mac stays awake while the build runs")
        elif options.caffeinate:
            add("warn", "caffeinate is missing, so the Mac may sleep during the build")
    elif host.os == "windows":
        add("ok" if host.arch == "x64" else "info", f"Windows {platform.release()} on {platform.machine()}")
        add("info", "Needs Visual Studio 2026 (18.0 or newer) with Desktop development with C++ and MFC/ATL, the Windows 11 SDK "
                    "and its Debugging Tools, long paths turned on, an NTFS disk (Chromium 158's docs/windows_build_instructions.md; not checked here)")
        if not shutil.which("vswhere") and not Path(r"C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe").exists():
            add("warn", "vswhere was not found: Visual Studio may not be installed")
    else:
        add("ok", f"Linux {platform.release()} on {platform.machine()}")
        add("info", "Needs Ubuntu 22.04 or like it with the packages of build/install-build-deps.sh (sudo; run it yourself once) "
                    "and gcc/clang headers for the sysroot download (Chromium 158's docs/linux/build_instructions.md; not checked here)")
    for tool in ("git",) + (("python3",) if host.os != "windows" else ()):
        if not shutil.which(tool):
            add("fail", f"{tool} is missing")
    if sys.version_info < (3, 9):
        add("fail", f"Python {platform.python_version()} is too old; this script needs 3.9 or newer")
    if host.os != "windows" and shutil.which("pgrep"):
        running = run_capture(["pgrep", "-fl", r"autoninja|ninja -|siso|automate-git|gclient"])
        mine = [line for line in running.splitlines() if "pgrep" not in line and str(os.getpid()) != line.split(" ")[0]]
        if mine:
            add("fail", "A build or sync is already running (" + mine[0][:70] + ")", "Wait for it or stop it, then run this again.")
    if " " in str(ctx.work):
        add("fail", f"The work folder has a space in its path: {ctx.work}", "Chromium's tools break on spaces: use --work-dir with another path.")
    for risky in ("Desktop", "Documents"):
        if (Path.home() / risky) in ctx.work.parents:
            add("warn", f"{ctx.work} is inside ~/{risky}, which iCloud may sync or evict files from", "Use a folder directly under your home folder.")
    # Disk.
    probe = ctx.work if ctx.work.exists() else nearest_existing(ctx.work)
    free_gib = shutil.disk_usage(probe).free / GIB
    continuing = (ctx.src / "chrome" / "VERSION").is_file()
    need = disk_need_gib(options.profile, host, continuing)
    if free_gib >= need:
        add("ok", f"{free_gib:,.0f} GiB free for the build ({need} GiB is what a build from nothing needs at its peak, the link)")
    elif continuing:
        add("warn", f"{free_gib:,.0f} GiB free, below the {need} GiB of a build from nothing", "A checkout is already there, so this goes on; the link needs up to 50 GiB at the end.")
    else:
        add("fail", f"{free_gib:,.0f} GiB free: the {options.profile} build needs about {need} GiB", "Free some space (Time Machine snapshots and ~/Library/Caches hold more than they show).")
    install_probe = nearest_existing(options.install_root)
    if shutil.disk_usage(install_probe).free < 2 * GIB:
        add("fail", f"Less than 2 GiB free where the result goes ({options.install_root})")
    # Memory.
    total, available, swap = system_memory()
    total_gb = total / GIB
    if total_gb and total_gb < 12:
        add("fail", f"{total_gb:.0f} GB of memory is too little to build Chromium")
    elif total_gb and total_gb < 32:
        add("warn", f"{total_gb:.0f} GB of memory: it builds, slowly, with the plan below. {ctx.resources.cores} cores",
            "Close other apps while it runs. If the link is killed, run again with --profile fast.")
    elif total_gb:
        add("ok", f"{total_gb:.0f} GB of memory")
    if available is not None:
        add("info", f"{available / GIB:.1f} GB can be used without swapping right now")
    if swap and swap[0] and swap[1] / swap[0] > 0.8:
        add("warn", f"The swap file is {swap[1] / swap[0]:.0%} full ({swap[1] / GIB:.1f} of {swap[0] / GIB:.1f} GB)", "Quit big apps or restart first: a compile that swaps from the start takes twice as long.")
    for note in ctx.resources.notes:
        add("info", note)
    add("info", f"plan: ninja -j {ctx.resources.jobs}"
        + (f", ThinLTO link threads {ctx.resources.thinlto_jobs}" if ctx.resources.thinlto_jobs else "")
        + (f", link pool {ctx.resources.link_pool}" if ctx.resources.link_pool else ""))
    if host.os == "macos" and "Battery Power" in run_capture(["pmset", "-g", "batt"]):
        add("warn", "The Mac is on battery power", "Plug it in: the build takes many hours.")
    if not offline:
        for url in ("https://chromium.googlesource.com/", "https://cef-builds.spotifycdn.com/index.json",
                    "https://raw.githubusercontent.com/chromiumembedded/cef/master/README.md", "https://storage.googleapis.com/"):
            if not reachable(url):
                add("warn", f"Could not reach {url}", "A sync needs it; check the connection.")
    return checks


def nearest_existing(path: Path) -> Path:
    for candidate in [path, *path.parents]:
        if candidate.exists():
            return candidate
    return Path("/")


def reachable(url: str) -> bool:
    try:
        request = urllib.request.Request(url, headers={"User-Agent": "sid-cef-build/1", "Range": "bytes=0-0"})
        with urllib.request.urlopen(request, timeout=15):
            return True
    except urllib.error.HTTPError:
        return True  # the server answered
    except (OSError, urllib.error.URLError):
        return False


def compiler_works() -> bool:
    """A one-line C program through Xcode's clang: it fails until the Xcode license is accepted."""
    with tempfile.TemporaryDirectory() as folder:
        source = Path(folder) / "t.c"
        source.write_text("int main(void) { return 0; }\n")
        result = subprocess.run(["xcrun", "clang", "-c", str(source), "-o", str(Path(folder) / "t.o")],
                                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        return result.returncode == 0


def mac_sdk_requirements(chromium_version: str, src: Path, offline: bool) -> Tuple[str, str, str]:
    """(the least macOS SDK, the one Chromium's bots use, where that was read) for a Chromium version: from the
    checkout when there is one, else Chromium's source over the network, else the built-in floor."""
    texts: Dict[str, Optional[str]] = {}
    for path in ("build/config/mac/mac_sdk_overrides.gni", "build/config/mac/mac_sdk.gni"):
        local = src / path
        text: Optional[str] = None
        if local.is_file():
            text = local.read_text(errors="replace")
        elif not offline:
            text = fetch_chromium_text(chromium_version, path)
        texts[path] = text
    minimum = parse_gni_string(texts["build/config/mac/mac_sdk_overrides.gni"] or "", "mac_sdk_min")
    official = parse_gni_string(texts["build/config/mac/mac_sdk.gni"] or "", "mac_sdk_official_version")
    where = "from Chromium's own build files" if minimum and official else "built-in default"
    return minimum or FALLBACK_MIN_SDK, official or FALLBACK_OFFICIAL_SDK, where


def fetch_chromium_text(version: str, path: str) -> Optional[str]:
    """A text file of Chromium's source at a release tag, from googlesource (it serves base64 with ?format=TEXT)."""
    url = CHROMIUM_TEXT_URL.format(version=version, path=path)
    try:
        request = urllib.request.Request(url, headers={"User-Agent": "sid-cef-build/1"})
        with urllib.request.urlopen(request, timeout=30) as response:
            return base64.b64decode(response.read()).decode("utf-8", errors="replace")
    except (OSError, ValueError, urllib.error.URLError):
        return None
