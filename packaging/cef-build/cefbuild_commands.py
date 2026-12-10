"""The status, clean and merge-index commands (split out of build.py)."""

from __future__ import annotations

import json
import platform
import shutil
from pathlib import Path
from typing import Optional, Sequence, Tuple

from cefbuild_config import GIB, MARKER, STAGES
from cefbuild_host import Pins
from cefbuild_system import human_seconds, parse_ninja_progress, run_capture, system_memory
from cefbuild_context import Context
from cefbuild_preflight import nearest_existing
from cefbuild_state import State
from cefbuild_install import merge_index_documents


# ---- Status ------------------------------------------------------------------------------------

def ninja_progress_from_logs(logs: Path) -> Optional[Tuple[int, int, str]]:
    """The newest [done/total] in the newest build log, with the log's name."""
    candidates = sorted(logs.glob("build-*.log"), key=lambda path: path.stat().st_mtime) if logs.is_dir() else []
    if not candidates:
        return None
    log = candidates[-1]
    try:
        size = log.stat().st_size
        with log.open("rb") as file:
            file.seek(max(0, size - 65536))
            tail = file.read().decode("utf-8", errors="replace").splitlines()
    except OSError:
        return None
    for line in reversed(tail):
        found = parse_ninja_progress(line)
        if found:
            return found[0], found[1], log.name
    return None


def show_status(ctx: Optional[Context], work: Path, logs: Path, say=print) -> int:
    state = State(work / "state.json")
    if not (work / MARKER).exists() and not state.path.exists():
        say(f"No build in {work}. Start one with: python3 packaging/cef-build/build.py")
        return 0
    say(f"Work folder: {work}")
    for key in ("cef_version", "profile", "host", "gn", "automate_sha256"):
        if key in state.data:
            say(f"  {key}: {state.data[key]}")
    for name in STAGES:
        entry = state.stage(name)
        if entry:
            extra = f"  {human_seconds(entry['seconds'])}" if "seconds" in entry else ""
            say(f"  {name:10} {entry.get('status', '?'):12} {entry.get('at', '')}{extra}")
        else:
            say(f"  {name:10} not started")
    progress = ninja_progress_from_logs(logs)
    if progress:
        done, total, name = progress
        say(f"Ninja ({name}): {done:,} of {total:,} steps, {done / total:.0%}")
    if platform.system() != "Windows" and shutil.which("pgrep"):
        running = [line for line in run_capture(["pgrep", "-fl", r"autoninja|ninja -|automate-git|gclient|cef-build/build.py"]).splitlines()
                   if "pgrep" not in line]
        say("Running now: " + (running[0][:100] if running else "nothing"))
    probe = nearest_existing(work)
    say(f"Disk free: {shutil.disk_usage(probe).free / GIB:,.0f} GiB")
    total, available, swap = system_memory()
    if total:
        say(f"Memory: {total / GIB:.0f} GB, {(available or 0) / GIB:.1f} GB free"
            + (f", swap {swap[1] / GIB:.1f} of {swap[0] / GIB:.1f} GB" if swap else ""))
    newest = sorted(logs.glob("*.log"), key=lambda path: path.stat().st_mtime)[-1:] if logs.is_dir() else []
    if newest:
        say(f"Newest log: {newest[0]} (tail -f it to watch)")
    return 0


# ---- Commands: clean, merge-index, CLI ---------------------------------------------------------

def release_tag(pins: Pins) -> str:
    """The GitHub release that holds the codec-enabled builds of a CEF version (.github/workflows/cef-build.yml)."""
    return f"cef-{pins.short}-codecs"


def command_clean(work: Path, yes: bool, say=print) -> int:
    if not work.exists():
        say(f"{work} does not exist.")
        return 0
    if not (work / MARKER).exists():
        raise SystemExit(f"{work} was not made by this script (no {MARKER}), so it is left alone.")
    size = 0
    for path in work.rglob("*"):
        try:
            if path.is_file() and not path.is_symlink():
                size += path.stat().st_size
        except OSError:
            pass
    say(f"{work} holds about {size / GIB:,.0f} GiB.")
    if not yes:
        if input("Remove it? [y/N] ").strip().lower() != "y":
            say("Left as it is.")
            return 1
    shutil.rmtree(work)
    say("Removed.")
    return 0


def command_merge_index(files: Sequence[str], out: str, say=print) -> int:
    documents = [json.loads(Path(name).read_text()) for name in files]
    merged = merge_index_documents(documents)
    Path(out).write_text(json.dumps(merged, indent=2) + "\n")
    say(f"Wrote {out}: " + ", ".join(f"{key} {len(value['versions'])}" for key, value in merged.items() if value["versions"]))
    return 0
