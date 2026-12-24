"""The notices that travel in every Sid archive: Sid's LICENSE, THIRD_PARTY.md, and CEF's own licence and credits.

A release is only complete with them: Chromium's, FFmpeg's and every crate's licence ask that their notice goes with the
binary. `notice_files` returns what to put in a package as (name inside the package, bytes), and the layout of each platform
puts them where its users look: next to the app inside the macOS bundle (`Contents/Resources`, CEF's under `CEF/`), in the
folder's root with a `CEF-` prefix on Windows and Linux (the names `packaging/build.py` has always used). A CEF built by
packaging/cef-build adds `CODECS.txt`, which says what the codecs in it are and who answers for them.
"""
from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path
from typing import Dict, List, Optional, Tuple

ROOT = Path(__file__).resolve().parents[1]
THIRD_PARTY = ROOT / "THIRD_PARTY.md"
LICENSE = ROOT / "LICENSE"
# CEF's own licence (BSD), kept here because download-cef leaves LICENSE.txt out of the SDK folder it makes.
CEF_LICENSE = ROOT / "third_party/cef/LICENSE.txt"
BUILD_RECORD = "sid-build.json"


def ensure_third_party(generate: bool = True) -> Path:
    """THIRD_PARTY.md, made from Cargo.lock when it is missing or older than it (so a release cannot ship notices that
    leave out a crate). Stops with the reason when it cannot be made."""
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import third_party  # noqa: E402

    if third_party.is_current(ROOT, THIRD_PARTY):
        return THIRD_PARTY
    if not generate:
        raise SystemExit("THIRD_PARTY.md is missing or older than Cargo.lock: run python3 packaging/third_party.py")
    print("THIRD_PARTY.md is missing or older than Cargo.lock: making it again")
    try:
        THIRD_PARTY.write_text(third_party.generate(ROOT), encoding="utf-8")
    except (SystemExit, OSError, subprocess.SubprocessError) as error:
        raise SystemExit(f"THIRD_PARTY.md could not be made: {error}")
    return THIRD_PARTY


def build_record(sdk: Path) -> Optional[Dict]:
    """What packaging/cef-build wrote beside an SDK it made (`sid-build.json`), or None for CEF's own download."""
    for candidate in (sdk.parent / BUILD_RECORD, sdk / BUILD_RECORD):
        if candidate.is_file():
            try:
                return json.loads(candidate.read_text())
            except ValueError:
                return None
    return None


def codecs_notice(record: Dict) -> str:
    codecs = record.get("codecs", {})
    names = ", ".join(name for name, on in (("H.264", codecs.get("h264")), ("AAC", codecs.get("aac"))) if on) or "none"
    engine = record.get("engine")
    engine_line = ""
    if engine:
        engine_line = (f"  Engine     Sid's own changes to CEF and Chromium, revision {engine.get('revision') or '?'} "
                       f"({len(engine.get('patches', []))} patches, {engine.get('files', 0)} files)\n")
    return f"""This Sid uses a Chromium Embedded Framework (CEF) that Sid's publisher built from source with the decoders for
patented codecs turned on (GN arguments proprietary_codecs=true and ffmpeg_branding=Chrome).

  CEF        {record.get("cef_version", "?")}
  Chromium   {record.get("chromium", "?")}
  Codecs     {names} (through FFmpeg, which Chromium contains)
  Profile    {record.get("profile", "?")}
  Built      {record.get("built", "?")}
  Archive    {record.get("archive", "?")} (sha1 {record.get("sha1", "?")})
{engine_line}
H.264 (AVC) and AAC are covered by patents that are licensed through patent pools. The publisher of this build answers for
those licences, not the people who use it. Widevine (DRM) is not part of this build, so protected video from services
that require it does not play.

FFmpeg is licensed under the GNU LGPL, version 2.1 or later. Chromium's copy is at
https://chromium.googlesource.com/chromium/third_party/ffmpeg and FFmpeg's own site is https://ffmpeg.org/ . The
licences of everything else in the engine are in CREDITS.html next to this file.
"""


def notice_files(sdk: Path, layout: str, generate: bool = True) -> List[Tuple[str, bytes]]:
    """What goes into a package, as (relative name, content). `layout` is "bundle" (CEF's files under CEF/) or "flat"
    (CEF's files in the root with a CEF- prefix)."""
    if layout not in ("bundle", "flat"):
        raise ValueError(layout)

    def cef_name(name: str) -> str:
        return f"CEF/{name}" if layout == "bundle" else f"CEF-{name}"

    files: List[Tuple[str, bytes]] = [("THIRD_PARTY.md", ensure_third_party(generate).read_bytes())]
    if LICENSE.is_file():
        files.append(("LICENSE.txt", LICENSE.read_bytes()))
    for name, candidates in (("LICENSE.txt", (sdk / "LICENSE.txt", sdk.parent / "CEF-LICENSE.txt", CEF_LICENSE)),
                             ("CREDITS.html", (sdk / "CREDITS.html",))):
        for candidate in candidates:
            if candidate.is_file():
                files.append((cef_name(name), candidate.read_bytes()))
                break
    record = build_record(sdk)
    if record is not None:
        files.append((cef_name("CODECS.txt"), codecs_notice(record).encode()))
    return files


def write_notices(directory: Path, sdk: Path, layout: str, generate: bool = True) -> List[str]:
    """Writes the notices under `directory`; returns the names written."""
    names: List[str] = []
    for name, content in notice_files(sdk, layout, generate):
        destination = directory / name
        destination.parent.mkdir(parents=True, exist_ok=True)
        destination.write_bytes(content)
        names.append(name)
    return names
