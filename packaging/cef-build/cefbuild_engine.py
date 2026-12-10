"""Sid's engine changes put into the checkout: the engine, check and compile-first work and the hooks (split out of build.py)."""

from __future__ import annotations

import filecmp
import hashlib
import importlib.util
import os
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path
from typing import Dict, List, Optional, Set, Tuple

from cefbuild_config import Failure
from cefbuild_system import run_capture
from cefbuild_engine_files import (
    engine_revision, patch_config_with, patch_files, registered_name, sid_patches, sid_source_files,
)
from cefbuild_context import Context, Step, autoninja_name, stage_steps
from cefbuild_run import run_step


def engine_fingerprint(ctx: Context) -> str:
    """What Sid's engine folder amounts to for this system; empty when there is nothing, so that a build without it keeps its fingerprints."""
    patches = sid_patches(ctx.engine, ctx.host)
    files = sid_source_files(ctx.engine, ctx.host)
    revision = engine_revision(ctx.engine)
    hooks = ctx.engine / "hooks.py"
    if not (patches or files or revision or hooks.is_file()):
        return ""
    digest = hashlib.sha256()
    for kind, name, path in patches:
        digest.update(registered_name(kind, name).encode() + b"\0" + path.read_bytes() + b"\0")
    for destination, path in files:
        digest.update(str(destination).encode() + b"\0" + path.read_bytes() + b"\0")
    digest.update(revision.encode())
    if hooks.is_file():
        digest.update(hooks.read_bytes())
    return digest.hexdigest()[:16]


def engine_summary(ctx: Context) -> Optional[dict]:
    """What the build record says of Sid's engine changes, or None when there are none."""
    patches = sid_patches(ctx.engine, ctx.host)
    files = sid_source_files(ctx.engine, ctx.host)
    revision = engine_revision(ctx.engine)
    if not (patches or files or revision):
        return None
    return {"revision": revision, "patches": [registered_name(kind, name) for kind, name, _ in patches], "files": len(files),
            "fingerprint": engine_fingerprint(ctx)}


def take_back_changed_patches(ctx: Context, say=print) -> List[str]:
    """CEF's patcher skips a patch it can read as applied and stops on one it can neither read nor apply, so a patch of Sid's that changed
    since it went in, or that changes lines of a file CEF's own patches changed, comes out of the tree first, last one first, and the patcher
    applies it again. (The reference app's note of 2026-11-05: a patch that shared a file with CEF's stopped every build after the first.)"""
    applied = ctx.cef_src / "patch" / "patches"
    if not applied.is_dir():
        return []
    current = {registered_name(kind, name): path for kind, name, path in sid_patches(ctx.engine, ctx.host)}
    cef_files: Set[str] = set()
    for path in applied.glob("*.patch"):
        if not path.name.startswith("sid_"):
            cef_files |= patch_files(path)
    taken: List[str] = []
    for path in sorted(applied.glob("sid_*.patch"), reverse=True):
        kind = "chromium" if path.name.startswith("sid_chromium_") else "cef"
        now = current.get(path.stem)
        changed = now is None or not filecmp.cmp(str(path), str(now), shallow=False)
        if not changed and not (kind == "chromium" and patch_files(path) & cef_files):
            continue
        tree = ctx.src if kind == "chromium" else ctx.cef_src
        text = path.read_bytes()
        reverse = ["git", "apply", "-p0", "--ignore-whitespace", "--reverse"]
        # A run that stopped earlier may have taken it out already.
        if subprocess.run(reverse + ["--check"], cwd=str(tree), input=text, stdout=subprocess.PIPE, stderr=subprocess.PIPE).returncode == 0:
            subprocess.run(reverse, cwd=str(tree), input=text, check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
            taken.append(path.name)
            say(f"    taken back, for the patcher to apply again: {path.name}")
    return taken


def register_sid_patches(ctx: Context, say=print) -> List[str]:
    """Puts Sid's patches into CEF's patch folder as sid_<kind>_<name>.patch and into its patch list after CEF's own; a patch that is no
    longer in the engine folder is dropped. Returns the registered names."""
    applied = ctx.cef_src / "patch" / "patches"
    config = ctx.cef_src / "patch" / "patch.cfg"
    if not applied.is_dir() or not config.is_file():
        raise Failure(f"There is no CEF checkout with a patch folder at {ctx.cef_src}: run the update stage first.")
    for stale in applied.glob("sid_*.patch"):
        stale.unlink()
    entries: List[Tuple[str, str]] = []
    for kind, name, path in sid_patches(ctx.engine, ctx.host):
        registered = registered_name(kind, name)
        shutil.copyfile(str(path), str(applied / f"{registered}.patch"))
        entries.append((registered, kind))
    config.write_text(patch_config_with(config.read_text(), entries))
    return [registered for registered, _ in entries]


def copy_sid_files(ctx: Context, say=print) -> int:
    """Copies Sid's new files into the Chromium tree. A file that is the same is left alone (its time stays, so ninja does not compile it
    again). Returns how many changed."""
    changed = 0
    for destination, source in sid_source_files(ctx.engine, ctx.host):
        target = ctx.src / destination
        data = source.read_bytes()
        if target.is_file() and target.read_bytes() == data:
            continue
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(data)
        shutil.copymode(str(source), str(target))
        changed += 1
    return changed


def run_engine(ctx: Context, say=print) -> None:
    """The engine stage: Sid's patches and files into the checkout, before CEF's patcher runs (configure)."""
    patches = sid_patches(ctx.engine, ctx.host)
    files = sid_source_files(ctx.engine, ctx.host)
    has_tree = (ctx.cef_src / "patch" / "patch.cfg").is_file()
    registered_before = has_tree and any((ctx.cef_src / "patch" / "patches").glob("sid_*.patch"))
    if not patches and not files and not registered_before:
        say("    no engine changes of Sid's in " + str(ctx.engine) + ": CEF is built as it is")
        return
    if not has_tree:
        raise Failure(f"There is no CEF checkout at {ctx.cef_src}: run the update stage first.")
    take_back_changed_patches(ctx, say)
    copied = copy_sid_files(ctx, say)
    names = register_sid_patches(ctx, say)
    revision = engine_revision(ctx.engine)
    say(f"    Sid's engine{(' revision ' + revision) if revision else ''}: {len(names)} patches registered, {copied} of {len(files)} files copied")


def run_check(ctx: Context, logs: Path, say=print) -> None:
    """The check stage: the checker of Sid's patches, before anything big is downloaded."""
    steps = stage_steps(ctx, "check")
    if ctx.options.skip_check:
        say("    --skip-check: Sid's patches are not checked")
        return
    if not steps:
        if sid_patches(ctx.engine, ctx.host):
            say(f"    WARNING: Sid has patches but there is no {ctx.engine / 'check_patches.py'}: nobody checks that they fit before the download")
        else:
            say("    no patches of Sid's to check")
        return
    for step in steps:
        run_step(ctx, step, logs / f"check-{time.strftime('%Y%m%d-%H%M%S')}.log", say)


def choose_early_targets(listing: str, names: Set[str]) -> List[str]:
    """From the output of `ninja -t targets all`, the object files whose source is called one of `names` (a name without its suffix)."""
    wanted: Set[str] = set()
    for line in listing.splitlines():
        target = line.split(":")[0]
        if target.endswith(".o") and os.path.splitext(os.path.basename(target))[0] in names:
            wanted.add(target)
    return sorted(wanted)


def early_names(ctx: Context) -> Set[str]:
    """The C++ files of Sid's: its new files and the Chromium and CEF files its patches change."""
    names: Set[str] = set()
    for destination, _ in sid_source_files(ctx.engine, ctx.host):
        if destination.suffix in (".cc", ".mm"):
            names.add(destination.stem)
    for _, _, path in sid_patches(ctx.engine, ctx.host):
        for changed in re.findall(r"^\+\+\+ ([^\t\n]+)", path.read_text(errors="replace"), re.MULTILINE):
            if changed.endswith((".cc", ".mm")):
                names.add(os.path.splitext(os.path.basename(changed))[0])
    return names


def run_compile_first(ctx: Context, log: Path, say=print) -> None:
    """--compile-first: builds the object files of Sid's own C++ before the rest, so that a patch or a file that no longer fits this Chromium
    fails a few minutes into the build. (The reference app saw one build compile everything twice with this, for a reason not found; it is
    off unless asked for.)"""
    names = early_names(ctx)
    if not names:
        say("    --compile-first: Sid has no C++ of its own to compile first")
        return
    ninja = ctx.src / "third_party" / "ninja" / ("ninja.exe" if ctx.host.os == "windows" else "ninja")
    listing = run_capture([str(ninja) if ninja.is_file() else "ninja", "-C", str(ctx.out), "-t", "targets", "all"], timeout=600)
    targets = choose_early_targets(listing, names)
    if not targets:
        raise Failure("--compile-first: Sid's files are not among the build's targets (the build files do not list them: cef/BUILD.gn).")
    say(f"    compiling Sid's own files first ({len(targets)} files)")
    run_step(ctx, Step("build", "Sid's own files first", [autoninja_name(ctx.host), "-j", str(ctx.resources.jobs), "-C",
                                                          str(ctx.out.relative_to(ctx.src)), *targets], ctx.src, ctx.environment()), log, say)


_HOOKS: Dict[str, object] = {}


def engine_hooks(engine: Path):
    """The module engine/hooks.py, loaded once, or None. Its functions before(ctx, stage, say) and after(ctx, stage, say) are optional."""
    key = str(engine)
    if key not in _HOOKS:
        module = None
        path = engine / "hooks.py"
        if path.is_file():
            try:
                spec = importlib.util.spec_from_file_location("sid_engine_hooks", path)
                module = importlib.util.module_from_spec(spec)  # type: ignore[arg-type]
                sys.modules["sid_engine_hooks"] = module
                spec.loader.exec_module(module)  # type: ignore[union-attr]
            except Exception as error:
                raise Failure(f"{path} could not be loaded: {error}")
        _HOOKS[key] = module
    return _HOOKS[key]


def call_hook(ctx: Context, name: str, stage: str, say=print) -> None:
    module = engine_hooks(ctx.engine)
    function = getattr(module, name, None) if module is not None else None
    if not callable(function):
        return
    try:
        function(ctx, stage, say)
    except Failure:
        raise
    except Exception as error:
        raise Failure(f"engine/hooks.py {name}() for the {stage} stage failed: {error}")
