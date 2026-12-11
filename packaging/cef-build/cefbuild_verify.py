"""The self-check of an installed SDK (split out of build.py)."""

from __future__ import annotations

import json
import mmap
import plistlib
import re
from pathlib import Path
from typing import Dict, List, Optional, Sequence

from cefbuild_host import Host, Pins
from cefbuild_preflight import Check
from cefbuild_install import sha1_file


# ---- The self-check ----------------------------------------------------------------------------

# Strings that exist in FFmpeg only when its H.264 and AAC decoders are compiled in. CEF's own builds
# (checked on CEF 158.0.7 from Spotify's CDN) hold none of them; the descriptions of codecs ("H.264 / AVC") are in
# both, so they are no evidence. A static hint only: Settings > About > Media codecs is the real test.
H264_MARKERS = (b"nal_length_size", b"is_avc")
AAC_MARKERS = (b"dual_mono_mode",)


def scan_markers(binary: Path, needles: Sequence[bytes]) -> Dict[bytes, bool]:
    found: Dict[bytes, bool] = {}
    with binary.open("rb") as file:
        with mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as data:
            for needle in needles:
                found[needle] = data.find(needle) != -1
    return found


def main_binary(sdk: Path, host: Host) -> Optional[Path]:
    candidates = {
        "macos": [sdk / "Chromium Embedded Framework.framework" / "Chromium Embedded Framework",
                  sdk / "Release" / "Chromium Embedded Framework.framework" / "Chromium Embedded Framework"],
        "windows": [sdk / "libcef.dll", sdk / "Release" / "libcef.dll"],
        "linux": [sdk / "libcef.so", sdk / "Release" / "libcef.so"],
    }[host.os]
    return next((path for path in candidates if path.is_file()), None)


def verify_distribution(sdk: Path, host: Host, pins: Pins, archive: Optional[Path] = None, args_gn: Optional[Path] = None) -> List[Check]:
    """The checks after a build, on the installed SDK: layout, version, codecs configured and (as a hint) compiled in."""
    checks: List[Check] = []

    def add(level: str, text: str, advice: str = "") -> None:
        checks.append(Check(level, text, advice))

    for name in ("archive.json", "CMakeLists.txt", "CREDITS.html", "include", "libcef_dll", "cmake"):
        add("ok" if (sdk / name).exists() else "fail", f"{name} {'is there' if (sdk / name).exists() else 'is missing'}")
    try:
        record = json.loads((sdk / "archive.json").read_text())
        good = (record.get("type") == "minimal" and record.get("name", "").startswith(f"cef_binary_{pins.short}+")
                and re.fullmatch(r"[0-9a-f]{40}", record.get("sha1", "")) is not None)
        add("ok" if good else "fail", f"archive.json names {record.get('name')} (sha1 {record.get('sha1', '')[:10]}…)")
        if archive is not None and archive.is_file():
            same = sha1_file(archive) == record.get("sha1")
            add("ok" if same else "fail", "the sha1 in archive.json is the archive's own" if same else "the sha1 in archive.json is not the archive's")
    except (OSError, ValueError):
        add("fail", "archive.json cannot be read")
    header = sdk / "include" / "cef_version.h"
    if header.is_file():
        found = re.search(r'#define CEF_VERSION "([^"]+)"', header.read_text(errors="replace"))
        same = bool(found) and found.group(1) == pins.cef_version
        add("ok" if same else "fail", f"include/cef_version.h says {found.group(1) if found else '?'}" + ("" if same else f", not {pins.cef_version}"))
    binary = main_binary(sdk, host)
    if binary is None:
        add("fail", "the engine library is missing (Chromium Embedded Framework / libcef)")
    else:
        size_mb = binary.stat().st_size / 1e6
        add("ok" if size_mb > 100 else "fail", f"{binary.name} is {size_mb:,.0f} MB")
        if host.os == "macos":
            try:
                with (sdk / "Chromium Embedded Framework.framework" / "Resources" / "Info.plist").open("rb") as file:
                    info = plistlib.load(file)
                short = info.get("CFBundleShortVersionString", "")
                add("ok" if short.startswith(pins.short) else "fail", f"the framework says version {short}")
            except (OSError, ValueError, plistlib.InvalidFileException):
                add("fail", "the framework's Info.plist cannot be read")
        for label, markers in (("H.264", H264_MARKERS), ("AAC", AAC_MARKERS)):
            hits = scan_markers(binary, markers)
            if all(hits.values()):
                add("ok", f"{label} decoder strings are in the library (a hint, not a test)")
            else:
                add("warn", f"no {label} decoder strings in the library", "A stock CEF build looks like this. If the GN arguments below are right, the strings may "
                    "differ in this FFmpeg: settle it with Settings > About > Media codecs in Sid.")
    if args_gn is not None:
        if args_gn.is_file():
            text = args_gn.read_text(errors="replace")
            proprietary = re.search(r"^\s*proprietary_codecs\s*=\s*true\s*$", text, re.MULTILINE) is not None
            branding = re.search(r'^\s*ffmpeg_branding\s*=\s*"Chrome"\s*$', text, re.MULTILINE) is not None
            add("ok" if proprietary and branding else "fail", "args.gn has proprietary_codecs=true and ffmpeg_branding=\"Chrome\""
                if proprietary and branding else "args.gn does not have proprietary_codecs=true and ffmpeg_branding=\"Chrome\"")
        else:
            add("info", f"{args_gn} is not there to read the GN arguments from")
    return checks


def print_checks(checks: Sequence[Check], say=print) -> bool:
    """Prints a check list; True when nothing failed."""
    marks = {"ok": "  ok  ", "warn": " warn ", "fail": " FAIL ", "info": " info "}
    for check in checks:
        say(f"[{marks[check.level]}] {check.text}")
        if check.advice and check.level in ("warn", "fail"):
            say(f"         {check.advice}")
    return not any(check.level == "fail" for check in checks)
