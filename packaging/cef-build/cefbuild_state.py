"""What the work folder remembers between runs (split out of build.py)."""

from __future__ import annotations

import contextlib
import hashlib
import json
import os
import time
from pathlib import Path
from typing import Dict

from cefbuild_config import Failure
from cefbuild_gn import format_gn_defines
from cefbuild_context import Context
from cefbuild_engine import engine_fingerprint


# ---- State -------------------------------------------------------------------------------------

@contextlib.contextmanager
def one_build_at_a_time(work: Path):
    """On Windows, holds a lock on the work folder while a build runs there. A second run would take the first one's
    unfinished download for a stopped one and delete it (`repair_partial_checkout`). The system drops the lock with the
    process. Elsewhere the build runs as it did."""
    if os.name != "nt":
        yield
        return
    import msvcrt
    work.mkdir(parents=True, exist_ok=True)
    with open(work / "build.lock", "a+") as handle:
        try:
            handle.seek(0)
            msvcrt.locking(handle.fileno(), msvcrt.LK_NBLCK, 1)
        except OSError:
            raise Failure(f"A build is already running in {work}. Watch that one: a second would delete its unfinished download.")
        try:
            yield
        finally:
            handle.seek(0)
            msvcrt.locking(handle.fileno(), msvcrt.LK_UNLCK, 1)


class State:
    """What the work folder remembers between runs: which stages finished, for which settings."""

    def __init__(self, path: Path):
        self.path = path
        self.data: dict = {"schema": 1, "stages": {}}
        if path.is_file():
            try:
                self.data = json.loads(path.read_text())
            except ValueError:
                pass
            self.data.setdefault("stages", {})

    def save(self) -> None:
        self.path.parent.mkdir(parents=True, exist_ok=True)
        partial = self.path.with_suffix(".tmp")
        partial.write_text(json.dumps(self.data, indent=2, sort_keys=True) + "\n")
        partial.replace(self.path)

    def stage(self, name: str) -> dict:
        return self.data["stages"].get(name, {})

    def mark(self, name: str, status: str, **extra) -> None:
        entry = self.data["stages"].setdefault(name, {})
        entry.update(extra)
        entry["status"] = status
        entry["at"] = time.strftime("%Y-%m-%d %H:%M:%S")
        self.save()


def fingerprint(ctx: Context, stage: str) -> str:
    """What a stage's result depends on; a finished stage is skipped only while it is the same."""
    parts: Dict[str, object] = {"pins": ctx.pins.cef_version, "host": ctx.host.index_key}
    if stage in ("update", "sync"):
        parts["pgo"] = ctx.pgo
    if stage in ("configure", "build", "distrib", "install"):
        parts["gn"] = format_gn_defines(ctx.gn)
        parts["thinlto"] = ctx.resources.thinlto_jobs
        parts["targets"] = list(ctx.targets)
    if stage in ("check", "engine", "configure", "build", "distrib", "install", "verify"):
        parts["engine"] = engine_fingerprint(ctx)
    return hashlib.sha256(json.dumps(parts, sort_keys=True).encode()).hexdigest()[:16]
