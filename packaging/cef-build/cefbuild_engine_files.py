"""Where Sid's engine changes are and what they amount to, without a checkout (split out of build.py)."""

from __future__ import annotations

import re
from pathlib import Path
from typing import Dict, List, Sequence, Set, Tuple

from cefbuild_config import Failure
from cefbuild_host import Host


# ---- Sid's engine changes (stream P) -----------------------------------------------------------
#
# packaging/cef-build/engine/ holds what Sid adds to CEF and Chromium, in the layout of the reference app's engine. Nothing in it is
# needed to build: with no patches and no files these functions do nothing and the build is CEF's with the codecs turned on.
#
#   patches/<part>/chromium/*.patch   changes to Chromium's own files (paths relative to chromium/src, made with `git diff --no-prefix`)
#   patches/<part>/cef/*.patch        changes to CEF's files (paths relative to chromium/src/cef)
#   src/<part>/<path in the tree>     new files, copied into chromium/src as they are (src/common/cef/libcef/x.cc -> chromium/src/cef/libcef/x.cc)
#   include/                          headers shared with the app, copied into chromium/src/cef/libcef/browser/sid/
#   REVISION                          a number raised on every change; it is kept in sid-build.json and CEF/CODECS.txt
#   check_patches.py                  `--cef-version <full> --system <os>`: exits 0 when every patch fits that Chromium and CEF
#   hooks.py                          optional: before(ctx, stage, say) and after(ctx, stage, say) are called around every stage
#
# <part> is `common` (every system) or the system's own (`macos`, `windows`, `linux`); a patch's name is in one place only. The stages:
#   check   before anything big is downloaded: check_patches.py (skipped by --skip-check, and when there is no checker or no patch)
#   engine  after the sync: take back the patches that changed since they went in, copy the files, put the patches in CEF's own patch list
#           (chromium/src/cef/patch/patch.cfg), where CEF's patcher applies them after its own when `configure` runs it
#   build   with --compile-first, Sid's own files are compiled before the rest, so that an error shows in minutes, not hours in

ENGINE_IGNORED = {".DS_Store", "__pycache__"}
INCLUDE_DESTINATION = Path("cef/libcef/browser/sid")
PATCH_BEGIN = "# BEGIN Sid (packaging/cef-build/build.py): Sid's patches, applied after CEF's own."
PATCH_END = "# END Sid"


def engine_parts(host: Host) -> Tuple[str, str]:
    """The parts of engine/patches and engine/src that a system's build takes: every system's, then its own."""
    return ("common", host.os)


def engine_files(base: Path) -> List[Path]:
    """The files below `base`, sorted, without the debris of editors and Python."""
    if not base.is_dir():
        return []
    return sorted(path for path in base.rglob("*")
                  if path.is_file() and not (set(path.parts) & ENGINE_IGNORED) and path.suffix != ".pyc")


def sid_source_files(engine: Path, host: Host) -> List[Tuple[Path, Path]]:
    """(destination below chromium/src, file in the engine folder) for every new file of Sid's, the system's own over the common one."""
    destinations: Dict[Path, Path] = {}
    for part in engine_parts(host):
        base = engine / "src" / part
        for path in engine_files(base):
            destinations[path.relative_to(base)] = path
    include = engine / "include"
    for path in engine_files(include):
        destinations[INCLUDE_DESTINATION / path.relative_to(include)] = path
    return sorted(destinations.items())


def sid_patches(engine: Path, host: Host) -> List[Tuple[str, str, Path]]:
    """(kind, file name, path) of Sid's patches for a system: Chromium's, then CEF's, each by name, every system's and the system's own as
    one list. The same name in two parts is an error: a patch is in one place."""
    found: List[Tuple[str, str, Path]] = []
    for kind in ("chromium", "cef"):
        named: Dict[str, Path] = {}
        for part in engine_parts(host):
            folder = engine / "patches" / part / kind
            if not folder.is_dir():
                continue
            for path in sorted(folder.glob("*.patch")):
                if path.name in named:
                    raise Failure(f"engine/patches: {kind}/{path.name} is both a patch of every system and one of {part}'s; a patch is in one place.")
                named[path.name] = path
        found += [(kind, name, named[name]) for name in sorted(named)]
    return found


def registered_name(kind: str, file_name: str) -> str:
    """How CEF's patch list knows a patch of Sid's: sid_<kind>_<name>, without .patch."""
    return f"sid_{kind}_{file_name[:-len('.patch')]}"


def engine_revision(engine: Path) -> str:
    revision = engine / "REVISION"
    if not revision.is_file():
        return ""
    lines = revision.read_text().strip().splitlines()
    return lines[0].strip() if lines else ""


def patch_config_with(text: str, entries: Sequence[Tuple[str, str]]) -> str:
    """CEF's patch.cfg with Sid's block replaced by one for `entries` ((registered name, kind) in order), or without any."""
    start = text.find("# BEGIN Sid")
    if start >= 0:
        end = text.find(PATCH_END, start)
        text = text[:start] + (text[end + len(PATCH_END):] if end >= 0 else "")
    text = text.rstrip("\n") + "\n"
    if not entries:
        return text
    lines = [PATCH_BEGIN, "patches += ["]
    for registered, kind in entries:
        lines.append(f"  {{'name': '{registered}', 'path': 'cef'}}," if kind == "cef" else f"  {{'name': '{registered}'}},")
    lines += ["]", PATCH_END]
    return text + "\n".join(lines) + "\n"


def patch_files(path: Path) -> Set[str]:
    """The files a patch changes (its `+++` lines)."""
    return set(re.findall(r"^\+\+\+ (\S+)", path.read_text(errors="replace"), re.MULTILINE))
