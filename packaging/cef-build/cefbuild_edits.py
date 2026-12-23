"""Local edits to Chromium's build files and the checkout, and CEF's automate-git.py (split out of build.py)."""

from __future__ import annotations

import hashlib
import shutil
import urllib.request

from cefbuild_config import AUTOMATE_URL, Failure
from cefbuild_host import Pins
from cefbuild_gn import thinlto_patch_text
from cefbuild_context import Context


# ---- Local edits to Chromium's build files and the checkout ------------------------------------

def apply_thinlto_jobs(ctx: Context, say=print) -> str:
    """Sets the ThinLTO link's thread count (or puts Chromium's `all` back). Returns what happened."""
    path = ctx.src / "build/config/compiler/BUILD.gn"
    if not path.is_file():
        return "missing"
    text = path.read_text(encoding="utf-8")
    new, result = thinlto_patch_text(text, ctx.resources.thinlto_jobs if ctx.options.profile == "official" else None)
    if result in ("set", "restored"):
        # In bytes, so that Chromium's file keeps its LF line endings on Windows too.
        path.write_bytes(new.encode("utf-8"))
    say(f"    ThinLTO link threads: {result}"
        + (f" ({ctx.resources.thinlto_jobs})" if result == "set" else "")
        + ("" if result != "missing" else " (Chromium's build files changed: the limit could not be applied)"))
    return result


def repair_partial_checkout(ctx: Context, say=print) -> None:
    """A checkout that was stopped while it was downloading has a .git and no version file; CEF's script then
    refuses to go on. It holds nothing worth keeping, so it is removed and the update fetches it again."""
    src = ctx.src
    if src.exists() and (src / ".git").exists() and not (src / "chrome" / "VERSION").is_file():
        say(f"    {src} is an unfinished download; removing it so that the update can start again")
        shutil.rmtree(src)


def automate_url(pins: Pins) -> str:
    return AUTOMATE_URL.format(branch=pins.branch)


def fetch_automate(ctx: Context, say=print) -> str:
    """CEF's automate-git.py of the pinned branch, saved in the work folder; returns its sha256."""
    ctx.work.mkdir(parents=True, exist_ok=True)
    url = automate_url(ctx.pins)
    say(f"    downloading {url}")
    request = urllib.request.Request(url, headers={"User-Agent": "sid-cef-build/1"})
    with urllib.request.urlopen(request, timeout=60) as response:
        data = response.read()
    digest = hashlib.sha256(data).hexdigest()
    pinned = ctx.options.automate_sha256.strip().lower()
    if pinned and pinned != digest:
        raise Failure(f"automate-git.py has sha256 {digest}, not the {pinned} that --automate-sha256 asks for.")
    # CEF's file starts with "Copyright (c) ... The Chromium Embedded Framework Authors" and defines these two options.
    if not (b"Chromium Embedded Framework" in data[:2000] and b"--download-dir" in data and b"--depot-tools-dir" in data):
        raise Failure("What was downloaded does not look like CEF's automate-git.py.")
    ctx.automate.write_bytes(data)
    say(f"    automate-git.py sha256 {digest}")
    return digest
