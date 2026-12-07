#!/usr/bin/env python3
"""Moves Sid's patches from one CEF/Chromium version to the next, from the public source alone.

  port_patch.py --from 156.0.30+g6028375+chromium-156.0.8078.96 --to 158.0.7 --patches ../sid-browser/engine/patches --out patches
  port_patch.py --from 158.0.7 --to 160.0.3 --patches patches --out /tmp/ported --system macos --only canvas

For each file of each patch it takes the file as the build has it before Sid's patches come (Chromium's file at the version's
tag with CEF's own patches applied, in CEF's order; see engine_source.py), at the old and at the new version, and
  1. applies the old patch to the old file          (ours: the old file with Sid's change),
  2. tries the old patch on the new file as it is   (status `refreshed` or `unchanged`),
  3. otherwise three-way merges: `git merge-file`, base = old file, ours = patched old file, theirs = new file
     (status `merged`); a merge with conflicts is NOT written as a patch: its merged file with markers goes to
     `<out>/CONFLICTS/` for a person to resolve (status `conflict`),
and writes the difference between the new file and the result as a new patch with real context. Every patch written is
checked: applied to the new file it must give exactly the merged text, and every line the old patch added must still be
in it. The exit code is 1 when a patch needs a person's attention. Standard library, and `git` for apply, merge-file and
diff. Nothing is written outside --out and the work folder; nothing is downloaded but single public text files.
"""
from __future__ import annotations

import argparse
import json
import os
import shutil
import subprocess
import sys
import tempfile
from dataclasses import dataclass, field
from pathlib import Path
from typing import Dict, List, Optional, Sequence, Tuple

sys.path.insert(0, str(Path(__file__).resolve().parent))
import engine_source as es  # noqa: E402

KINDS = (("chromium", ""), ("cef", "cef"))


@dataclass
class FileResult:
    path: str
    status: str                  # unchanged | refreshed | merged | conflict | old-fails | new-file | empty
    patch: str = ""              # the new patch text of this file ("" when none could be made)
    merged: str = ""             # the merged file (with markers for a conflict)
    conflicts: int = 0
    notes: List[str] = field(default_factory=list)


def added_lines(patch_text: str) -> List[str]:
    """The lines a patch adds, without their `+`, leaving out blank ones."""
    lines = []
    for line in patch_text.splitlines():
        if line.startswith("+") and not line.startswith("+++") and line[1:].strip():
            lines.append(line[1:])
    return lines


def git_diff_hunks(old_text: str, new_text: str, relative: str, scratch: Path) -> str:
    """The patch (-p0, `diff --git path path`) that turns `old_text` into `new_text`, "" when they are the same. Made by git, so
    the hunks carry the function names git finds."""
    if old_text == new_text:
        return ""
    for side, text in (("a", old_text), ("b", new_text)):
        target = scratch / side / relative
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_text(text, errors="surrogateescape")
    result = subprocess.run(["git", "diff", "--no-index", "--no-prefix", "--unified=3", "--no-color",
                             f"a/{relative}", f"b/{relative}"], cwd=str(scratch), capture_output=True)
    if result.returncode not in (0, 1):
        raise SystemExit(f"git diff failed: {result.stderr.decode(errors='replace')}")
    out = result.stdout.decode(errors="surrogateescape")
    start = out.find("\n@@")
    if start < 0:
        return ""
    return f"diff --git {relative} {relative}\n--- {relative}\n+++ {relative}" + out[start:]


def merge3(ours: str, base: str, theirs: str, scratch: Path) -> Tuple[str, int]:
    """`git merge-file`: the changes that lead from `base` to `theirs`, put into `ours`. (text, number of conflicts)."""
    folder = scratch / "merge"
    folder.mkdir(parents=True, exist_ok=True)
    paths = []
    for name, text in (("ours", ours), ("base", base), ("theirs", theirs)):
        path = folder / name
        path.write_text(text, errors="surrogateescape")
        paths.append(str(path))
    result = subprocess.run(["git", "merge-file", "-p", "--diff3", "-L", "sid (the old patch's result)", "-L", "old version",
                             "-L", "new version", *paths], capture_output=True)
    if result.returncode < 0 or result.returncode >= 127:
        raise SystemExit(f"git merge-file failed: {result.stderr.decode(errors='replace')}")
    return result.stdout.decode(errors="surrogateescape"), result.returncode


def apply_to_text(base: str, part_text: str, relative: str, scratch: Path, name: str) -> Tuple[bool, str, str]:
    """Applies one file's part of a patch to `base` text. (ok, new text, git's message)."""
    folder = scratch / name
    if folder.exists():
        shutil.rmtree(folder)
    target = folder / relative
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(base, errors="surrogateescape")
    ok, message = es.git_apply(folder, part_text)
    return ok, target.read_text(errors="surrogateescape") if ok else "", message


def port_file(path: str, old_part: str, old_base: Optional[str], new_base: Optional[str], scratch: Path) -> FileResult:
    """One file of a patch from the old version to the new (`path` as the patch names it, relative to the folder it applies in).
    `old_base` and `new_base` are the texts before Sid's patch."""
    result = FileResult(path, "empty")
    if new_base is None:
        result.status = "conflict"
        result.notes.append("the file is not in the new version (moved or removed?)")
        return result
    if old_base is None:
        result.status = "old-fails"
        result.notes.append("the file is not in the old version, so the old patch cannot be read against it")
        ok, patched, message = apply_to_text(new_base, old_part, path, scratch, "direct")
        if ok:
            result.merged = patched
            result.patch = git_diff_hunks(new_base, patched, path, scratch)
            result.status = "refreshed"
            result.notes = [f"applied directly to the new file (the old one is not available)"]
        return result
    old_ok, old_patched, old_message = apply_to_text(old_base, old_part, path, scratch, "old")
    if not old_ok:
        result.notes.append(f"the old patch does not apply to the old version either: {old_message.splitlines()[0] if old_message else ''}")
    direct_ok, direct, direct_message = apply_to_text(new_base, old_part, path, scratch, "direct")
    if direct_ok:
        result.merged = direct
        result.patch = git_diff_hunks(new_base, direct, path, scratch)
        result.status = "unchanged" if _same_hunks(result.patch, old_part) else "refreshed"
    elif old_ok:
        merged, conflicts = merge3(old_patched, old_base, new_base, scratch)
        result.merged = merged
        result.conflicts = conflicts
        if conflicts:
            result.status = "conflict"
            result.notes.append(f"{conflicts} conflict(s) between Sid's change and what changed upstream; the merged file with markers is kept")
            return result
        result.patch = git_diff_hunks(new_base, merged, path, scratch)
        result.status = "merged"
    else:
        result.status = "old-fails"
        result.notes.append("the old patch applies to neither version: it needs rewriting by hand")
        return result
    if not result.patch:
        result.status = "empty"
        result.notes.append("the new file already has this change: the patch is no longer needed")
        return result
    check_ok, check_text, check_message = apply_to_text(new_base, result.patch, path, scratch, "check")
    if not check_ok or check_text != result.merged:
        result.status = "conflict"
        result.notes.append("the new patch does not reproduce the merged file: " + (check_message or "a different text"))
        return result
    present = set(check_text.splitlines())
    lost = [line for line in added_lines(old_part) if line not in present]
    if lost:
        result.notes.append(f"{len(lost)} line(s) the old patch added are not in the new file as they were (adapted by the merge): "
                            + " | ".join(line.strip()[:60] for line in lost[:3]))
    return result


def _same_hunks(new_patch: str, old_patch: str) -> bool:
    """Whether the regenerated patch is the old one, ignoring `index` lines and trailing blanks: then nothing moved."""
    def normal(text: str) -> List[str]:
        return [line.rstrip() for line in text.splitlines() if not line.startswith("index ")]
    return normal(new_patch) == normal(old_patch)


@dataclass
class PatchResult:
    name: str
    part: str
    kind: str
    files: List[FileResult]
    text: str = ""

    @property
    def status(self) -> str:
        order = ["conflict", "old-fails", "merged", "refreshed", "unchanged", "empty", "new-file"]
        found = [file.status for file in self.files] or ["empty"]
        return next(status for status in order if status in found)

    @property
    def needs_attention(self) -> bool:
        return any(file.status in ("conflict", "old-fails") for file in self.files)


def port_patch_text(name: str, kind: str, patch_text: str, old_tree: es.Tree, new_tree: es.Tree, scratch: Path,
                    part: str = "common") -> PatchResult:
    """One patch file. Paths in `patch_text` are relative to the folder its kind applies in ("" or "cef")."""
    folder = dict(KINDS)[kind]
    results: List[FileResult] = []
    texts: List[str] = []
    for number, (path, is_new, part_text) in enumerate(es.split_patch(patch_text)):
        relative = es.relative_to_src(folder, path)
        if is_new:
            results.append(FileResult(path, "new-file", part_text, notes=["a new file: carried over as it is"]))
            texts.append(part_text)
            continue
        file_scratch = scratch / f"{part}-{kind}-{name}-{number}"
        # The tree's paths are from src; the patch's from its folder: apply in the folder, compare by the patch's own path.
        old_base = old_tree.read(relative)
        new_base = new_tree.read(relative)
        # port_file applies "path" inside a folder, so give it the path as the patch names it.
        result = port_file(path, part_text, old_base, new_base, file_scratch)
        results.append(result)
        if result.patch:
            texts.append(result.patch if result.patch.endswith("\n") else result.patch + "\n")
    return PatchResult(name, part, kind, results, "".join(texts))


def collect_patches(root: Path, systems: Sequence[str]) -> List[Tuple[str, str, str, Path]]:
    """(part, kind, name, path) of every patch under a patches root, for the parts `common` and the systems."""
    found = []
    for part in ("common",) + tuple(systems):
        for kind, _ in KINDS:
            folder = Path(root) / part / kind
            for path in sorted(folder.glob("*.patch")) if folder.is_dir() else []:
                found.append((part, kind, path.stem, path))
    return found


def paths_wanted(items: Sequence[Tuple[str, str, str, Path]]) -> List[str]:
    wanted: List[str] = []
    for _, kind, _, path in items:
        folder = dict(KINDS)[kind]
        for file, is_new in es.files_of(path.read_text()):
            if not is_new:
                wanted.append(es.relative_to_src(folder, file))
    return list(dict.fromkeys(wanted))


def write_results(results: Sequence[PatchResult], out: Path) -> None:
    for result in results:
        folder = out / result.part / result.kind
        if result.text and not result.needs_attention:
            folder.mkdir(parents=True, exist_ok=True)
            (folder / f"{result.name}.patch").write_text(result.text, errors="surrogateescape")
        for file in result.files:
            if file.status == "conflict" and file.merged:
                target = out / "CONFLICTS" / result.part / result.kind / result.name / file.path
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(file.merged, errors="surrogateescape")


def report_lines(results: Sequence[PatchResult]) -> List[str]:
    lines = []
    for result in results:
        lines.append(f"  {result.status:<10} {result.part}/{result.kind}/{result.name}")
        for file in result.files:
            if file.notes and file.status != "new-file":
                for note in file.notes:
                    lines.append(f"             {file.path}: {note}")
    return lines


def main(argv: Optional[Sequence[str]] = None, fetcher: Optional[es.Fetcher] = None) -> int:
    parser = argparse.ArgumentParser(description="Move Sid's patches from one CEF and Chromium version to the next.")
    parser.add_argument("--from", dest="old", required=True, help="the version the patches are for (full: 156.0.30+g6028375+chromium-156.0.8078.96)")
    parser.add_argument("--to", dest="new", default="", help="the version to port to (full, or short like 158.0.7; default: the pin of third_party/cef/manifest.toml)")
    parser.add_argument("--patches", type=Path, default=es.ENGINE / "patches", help="the patches to port: <part>/<chromium|cef>/*.patch")
    parser.add_argument("--out", type=Path, required=True, help="where the ported patches go (same layout)")
    parser.add_argument("--system", choices=es.SYSTEMS + ("all",), default="all", help="the common patches and this system's own (default: every system's)")
    parser.add_argument("--only", action="append", default=[], help="a patch name (without .patch); repeatable")
    parser.add_argument("--work", type=Path, help="the work folder (default: a temporary one)")
    parser.add_argument("--keep", action="store_true", help="keep the work folder")
    parser.add_argument("--json", type=Path, help="write the report as JSON")
    args = parser.parse_args(argv)

    fetcher = fetcher or es.Fetcher()
    old = es.resolve_version(args.old, fetcher)
    new = es.resolve_version(args.new or es.manifest_short_version(), fetcher)
    systems = es.SYSTEMS if args.system == "all" else (args.system,)
    items = collect_patches(args.patches, systems)
    if args.only:
        items = [item for item in items if item[2] in args.only]
    if not items:
        raise SystemExit(f"No patches under {args.patches}.")
    print(f"Porting {len(items)} patch(es) from CEF {old.full} to {new.full}.")

    work = Path(args.work) if args.work else Path(tempfile.mkdtemp(prefix="sid-port-"))
    try:
        wanted = paths_wanted(items)
        print(f"{len(wanted)} file(s) of Chromium and CEF are touched; reading them at both versions (cached on disk).")
        old_tree, _ = es.base_tree(fetcher, old, work / "old", wanted, say=lambda text: None)
        new_tree, _ = es.base_tree(fetcher, new, work / "new", wanted, say=lambda text: None)
        results = [port_patch_text(name, kind, path.read_text(), old_tree, new_tree, work / "scratch", part)
                   for part, kind, name, path in items]
        write_results(results, args.out)
        print("\n".join(report_lines(results)))
        counts: Dict[str, int] = {}
        for result in results:
            counts[result.status] = counts.get(result.status, 0) + 1
        print("\n" + ", ".join(f"{count} {status}" for status, count in sorted(counts.items())))
        if args.json:
            args.json.write_text(json.dumps([{"name": r.name, "part": r.part, "kind": r.kind, "status": r.status,
                                              "files": [{"path": f.path, "status": f.status, "notes": f.notes} for f in r.files]}
                                             for r in results], indent=2) + "\n")
        bad = [result for result in results if result.needs_attention]
        if bad:
            print(f"\n{len(bad)} patch(es) need a person: {', '.join(r.name for r in bad)}. "
                  f"See {args.out / 'CONFLICTS'} for the merged files with markers.")
            return 1
        return 0
    finally:
        if args.keep:
            print(f"Work folder kept: {work}")
        elif not args.work:
            shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
