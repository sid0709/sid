#!/usr/bin/env python3
"""Says whether this checkout builds the published sid-harness, as `main` must (AGENTS.md, Dependencies).

A branch may build against the sibling checkout while the harness change it needs is not published yet: the root
Cargo.toml's `[patch.crates-io]` then has `sid-harness = { path = "../sid-harness" }`, and Cargo.lock gives the crate
no registry source. Before the branch goes into main, that release is published, the patch line goes and Cargo.lock
pins the registry again. CI runs this on every pull request into main and every push to it.

    python3 packaging/harness_pin.py              exit 1, saying what to do, when the checkout builds another harness
    python3 packaging/harness_pin.py --root DIR   look at another checkout

Only the Python standard library, from Python 3.9.
"""
from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

CRATE = "sid-harness"
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
ROOT = Path(__file__).resolve().parents[1]
# A table's header (`[patch.crates-io]`), and a key at the start of a line (`sid-harness = …`, quoted or not).
HEADER = re.compile(r"^\s*\[(?P<name>[^\[\]]+)\]\s*(?:#.*)?$")
KEY = re.compile(r'^\s*"?(?P<key>[A-Za-z0-9_-]+)"?\s*=')
FIX = (
    "main builds only the published sid-harness (AGENTS.md, Dependencies): publish the release the change needs, "
    "raise the sid-harness requirement in Cargo.toml to it, remove the patch line and run `cargo update -p sid-harness`."
)


def patched(manifest: str) -> list[str]:
    """The `[patch…]` tables of a Cargo manifest or config that give sid-harness a source of their own."""
    found: list[str] = []
    table = ""
    for line in manifest.splitlines():
        header = HEADER.match(line)
        if header:
            table = header.group("name").strip()
            # `[patch.crates-io.sid-harness]`: the crate's own table.
            if table.startswith("patch.") and table.split(".")[-1].strip('"') == CRATE:
                found.append(table)
            continue
        key = KEY.match(line)
        if table.startswith("patch.") and key and key.group("key") == CRATE:
            found.append(table)
    return found


def lock_sources(lock: str) -> list[str]:
    """The source Cargo.lock gives each sid-harness package: empty for one built from a path."""
    sources = []
    for package in lock.split("[[package]]")[1:]:
        fields = dict(re.findall(r'^(name|source) = "([^"]*)"', package, re.MULTILINE))
        if fields.get("name") == CRATE:
            sources.append(fields.get("source", ""))
    return sources


def problems(root: Path) -> list[str]:
    """What keeps the checkout at `root` from building the published sid-harness, one line each."""
    found = []
    configs = [root / "Cargo.toml", root / ".cargo" / "config.toml", root / ".cargo" / "config"]
    for config in configs:
        if config.is_file():
            for table in patched(config.read_text(encoding="utf-8")):
                where = config.relative_to(root)
                found.append(f"{where}: [{table}] points {CRATE} at a source of its own.")
    lock = root / "Cargo.lock"
    if lock.is_file():
        for source in lock_sources(lock.read_text(encoding="utf-8")):
            if source != REGISTRY:
                found.append(f"Cargo.lock: {CRATE} comes from {source or 'a path'}, not from crates.io.")
    return found


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Checks that the checkout builds the published sid-harness.")
    parser.add_argument("--root", type=Path, default=ROOT, help="the checkout to look at (default: this one)")
    args = parser.parse_args(argv)
    found = problems(args.root)
    if not found:
        print(f"{CRATE}: the published crate, pinned to crates.io.")
        return 0
    for problem in found:
        print(problem, file=sys.stderr)
    print(FIX, file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
