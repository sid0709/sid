#!/usr/bin/env python3
"""Builds CEF (Chromium) from source with H.264 and AAC, as fast as it can run, and installs it where Sid takes it.

Why: CEF's public builds leave out the patented codecs (`proprietary_codecs=true ffmpeg_branding=Chrome` turns
them on), so a page that plays H.264 video or AAC audio cannot be played. docs/cef-codecs.md says why, what is
covered (H.264, AAC; not DRM) and what the owner takes on by publishing the result.

    python3 packaging/cef-build/build.py --dry-run          every step and command, nothing runs
    python3 packaging/cef-build/build.py                    the official build (PGO + ThinLTO), start to finish
    python3 packaging/cef-build/build.py --profile fast     no LTO, no PGO: the fallback when the link runs out of memory
    python3 packaging/cef-build/build.py --status           where a running or stopped build is
    python3 packaging/cef-build/build.py clean              remove the work folder (about 100 GB)
    python3 packaging/cef-build/build.py merge-index A.json B.json --out index.json

What it does, as stages that can be repeated (a stopped build continues where it was; gclient sync and ninja are
incremental): preflight, tools (depot_tools and CEF's automate-git.py), update (CEF and Chromium at the pinned
versions, without Chromium's history), sync (dependencies and hooks), configure (CEF's patches and `gn gen`),
build (ninja), distrib (CEF's make_distrib), install (the layout `download-cef` makes), verify.

The version comes from third_party/cef/manifest.toml (or --cef-version); the CEF branch, commit and Chromium version
are derived from CEF's build index and the archive name, never written here. The result is
`<install-root>/<version>-codecs/cef_<os>_<arch>`: point CEF_PATH at it. Standard library only (Python 3.9+). Every
GN argument, the pitfalls it avoids (Siso, field trials, dcheck) and the numbers behind the memory plan are in
docs/cef-codecs.md. Written on a Mac without running a build: --dry-run is what has been run.
"""
from __future__ import annotations

import argparse
import base64
import filecmp
import hashlib
import importlib.util
import json
import mmap
import os
import platform
import plistlib
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.error
import urllib.request
from dataclasses import dataclass, field
from pathlib import Path
from typing import Dict, Iterable, List, Optional, Sequence, Set, Tuple

# The parts live in sibling modules (a folder whose name has a hyphen is no package): the folder goes on sys.path so that
# they import when this file is loaded by path (the tests do) and not only when it is run from its own folder.
sys.path.insert(0, str(Path(__file__).resolve().parent))
from cefbuild_config import (  # noqa: E402,F401
    AUTOMATE_URL, CHROMIUM_TEXT_URL, COMMON_ENV, DEFAULT_INDEX, DEPOT_TOOLS_URL, ENGINE, FALLBACK_MIN_SDK,
    FALLBACK_OFFICIAL_SDK, Failure, GIB, INDEX_PLATFORMS, MANIFEST, MARKER, NO_CASCADE, PROFILES, ROOT,
    SCRIPT_REVISION, STAGES,
)
from cefbuild_host import (  # noqa: E402,F401
    CEF_VERSION_PATTERN, Host, Pins, current_host, host_for, index_entry, load_json_source, manifest_value,
    pins_from_archive_names, resolve_pins,
)
from cefbuild_gn import (  # noqa: E402,F401
    Resources, THINLTO_LINE, format_gn_defines, gn_args, plan_resources, thinlto_patch_text,
)
from cefbuild_system import (  # noqa: E402,F401
    human_seconds, parse_gni_string, parse_ninja_progress, parse_swapusage, parse_vm_stat, parse_xcode_version,
    run_capture, system_memory, version_tuple,
)
from cefbuild_engine_files import (  # noqa: E402,F401
    ENGINE_IGNORED, INCLUDE_DESTINATION, PATCH_BEGIN, PATCH_END, engine_files, engine_parts, engine_revision,
    patch_config_with, patch_files, registered_name, sid_patches, sid_source_files,
)
from cefbuild_context import (  # noqa: E402,F401
    Context, Options, Step, autoninja_name, gclient_name, stage_steps,
)
from cefbuild_preflight import (  # noqa: E402,F401
    Check, compiler_works, disk_need_gib, fetch_chromium_text, mac_sdk_requirements, nearest_existing,
    preflight_checks, reachable,
)
from cefbuild_run import (  # noqa: E402,F401
    execute, run_step, start_caffeinate, stop_group,
)
from cefbuild_edits import (  # noqa: E402,F401
    apply_thinlto_jobs, automate_url, fetch_automate, repair_partial_checkout,
)
from cefbuild_engine import (  # noqa: E402,F401
    _HOOKS, call_hook, choose_early_targets, copy_sid_files, early_names, engine_fingerprint, engine_hooks,
    engine_summary, register_sid_patches, run_check, run_compile_first, run_engine, take_back_changed_patches,
)
from cefbuild_state import (  # noqa: E402,F401
    State, fingerprint, one_build_at_a_time,
)
from cefbuild_install import (  # noqa: E402,F401
    archive_json_text, build_record, do_install, find_distribution, index_document, layout_like_download_cef,
    merge_index_documents, safe_extract, sha1_file,
)
from cefbuild_verify import (  # noqa: E402,F401
    AAC_MARKERS, H264_MARKERS, main_binary, print_checks, scan_markers, verify_distribution,
)
from cefbuild_commands import (  # noqa: E402,F401
    command_clean, command_merge_index, ninja_progress_from_logs, release_tag, show_status,
)
from cefbuild_plan import (  # noqa: E402,F401
    describe_stage, make_context, print_plan,
)


def should_run(ctx: Context, state: State, stage: str, ran_before: bool) -> bool:
    options = ctx.options
    if options.only:
        return stage in options.only
    if stage in options.redo or ran_before or stage in ("preflight", "tools"):
        return True
    entry = state.stage(stage)
    return not (entry.get("status") == "done" and entry.get("fingerprint") == fingerprint(ctx, stage))


def run_pipeline(ctx: Context, say=print) -> int:
    options = ctx.options
    work = ctx.work
    work.mkdir(parents=True, exist_ok=True)
    (work / MARKER).write_text("Made by packaging/cef-build/build.py; `build.py clean` may remove this folder.\n")
    state = State(ctx.state_file)
    for key, value in (("cef_version", ctx.pins.cef_version), ("profile", options.profile), ("host", ctx.host.index_key),
                       ("gn", format_gn_defines(ctx.gn))):
        previous = state.data.get(key)
        if previous and previous != value and not options.force and key in ("cef_version", "profile"):
            raise SystemExit(f"The work folder was made for {key} {previous}; this run asks for {value}. Changing the profile compiles "
                             "everything again (5 to 15 hours) and another CEF version needs a fresh checkout. Use --force to go on "
                             f"(for a new version, run `build.py clean` first), or another --work-dir.")
        state.data[key] = value
    state.save()
    caffeinate = start_caffeinate(say) if options.caffeinate else None
    started_all = time.time()
    ran_before = False
    try:
        for stage in STAGES:
            if not should_run(ctx, state, stage, ran_before):
                if not options.only:
                    say(f"[{stage}] done before, skipped (--redo {stage} runs it again)")
                if options.stop_after == stage:
                    break
                continue
            say(f"[{stage}] {time.strftime('%H:%M:%S')}")
            began = time.time()
            state.mark(stage, "running", started=time.strftime("%Y-%m-%d %H:%M:%S"))
            try:
                call_hook(ctx, "before", stage, say)
                run_stage(ctx, state, stage, say)
                call_hook(ctx, "after", stage, say)
            except (Failure, SystemExit) as error:
                state.mark(stage, "failed", error=str(error))
                raise
            except KeyboardInterrupt:
                state.mark(stage, "interrupted")
                say(f"\nStopped during {stage}. Run the same command again to go on from there.")
                return 130
            state.mark(stage, "done", seconds=round(time.time() - began), fingerprint=fingerprint(ctx, stage))
            if stage not in NO_CASCADE:
                ran_before = True
            if options.stop_after == stage:
                say(f"Stopped after {stage}, as asked.")
                break
        else:
            say(f"\nAll stages are done ({human_seconds(time.time() - started_all)} in this run).")
            say(f"Use it:  export CEF_PATH={ctx.sdk_dir}")
            say("Then:    python3 packaging/build.py   (or cargo build; docs/cef-codecs.md has the rest)")
    finally:
        if caffeinate is not None:
            caffeinate.terminate()
    return 0


def run_stage(ctx: Context, state: State, stage: str, say) -> None:
    logs = ctx.logs
    stamp = time.strftime("%Y%m%d-%H%M%S")
    if stage == "preflight":
        checks = preflight_checks(ctx)
        ok = print_checks(checks, say)
        previous = state.data.get("xcode")
        if ctx.host.os == "macos":
            now = " ".join(parse_xcode_version(run_capture(["xcodebuild", "-version"])))
            if previous and previous != now and (ctx.out / "build.ninja").is_file() and not ctx.options.adopt_xcode:
                raise Failure(f"Xcode was {previous} when this build folder was generated and is {now} now: ninja would compile everything "
                              "again (8 hours or more). Put the old Xcode back, or accept that with --adopt-xcode.")
            state.data["xcode"] = now
            state.save()
        if not ok and not ctx.options.force:
            raise Failure("Something above must be fixed first (--force goes on anyway).")
        return
    if stage == "check":
        run_check(ctx, logs, say)
        return
    if stage == "engine":
        run_engine(ctx, say)
        return
    if stage == "tools":
        for step in stage_steps(ctx, stage):
            run_step(ctx, step, logs / f"tools-{stamp}.log", say)
        state.data["automate_sha256"] = fetch_automate(ctx, say)
        state.save()
        return
    if stage == "update":
        repair_partial_checkout(ctx, say)
    if stage == "configure":
        # CEF's patcher runs again on the tree: give it Chromium's file as it expects it, and edit after.
        path = ctx.src / "build/config/compiler/BUILD.gn"
        if path.is_file():
            restored, result = thinlto_patch_text(path.read_text(encoding="utf-8"), None)
            if result == "restored":
                path.write_bytes(restored.encode("utf-8"))
    if stage == "build" and ctx.options.compile_first:
        run_compile_first(ctx, logs / f"{stage}-{stamp}.log", say)
    for step in stage_steps(ctx, stage):
        run_step(ctx, step, logs / f"{stage}-{stamp}.log", say)
    if stage == "configure":
        if ctx.options.profile == "official" and ctx.resources.thinlto_jobs:
            if apply_thinlto_jobs(ctx, say) == "set":
                run_step(ctx, Step(stage, "regenerate the build files after the ThinLTO edit", [shutil.which("gn") or "gn", "gen", str(ctx.out.relative_to(ctx.src))],
                                   ctx.src, ctx.environment()), logs / f"{stage}-{stamp}.log", say)
        if not (ctx.out / "args.gn").is_file():
            raise Failure(f"CEF generated no {ctx.out}/args.gn")
        say(f"    args.gn:\n      " + (ctx.out / "args.gn").read_text().replace("\n", "\n      "))
        if ctx.options.profile == "official" and ctx.pgo:
            if not any((ctx.src / "chrome" / "build").rglob("*.profdata")):
                say("    WARNING: no PGO profile (*.profdata) was found under chrome/build. gclient's hook downloads it when the .gclient file "
                    "has checkout_pgo_profiles=True; ninja stops at its first compile if it is missing. If that happens: "
                    "--redo update --redo sync, or build with --no-pgo.")
    if stage == "distrib":
        find_distribution(ctx)
    if stage == "install":
        do_install(ctx, say)
    if stage == "verify":
        archive = ctx.install_dir / ctx.pins.archive_name(ctx.host)
        checks = verify_distribution(ctx.sdk_dir, ctx.host, ctx.pins, archive, ctx.out / "args.gn")
        if not print_checks(checks, say):
            raise Failure("The self-check failed; the SDK is in place but should not be used until that is understood.")


def dry_run(ctx: Context, say=print) -> int:
    print_plan(ctx, say)
    say("")
    for stage in STAGES:
        if ctx.options.only and stage not in ctx.options.only:
            continue
        describe_stage(ctx, stage, say)
        if stage == "preflight":
            print_checks(preflight_checks(ctx, offline=True), say)
        say("")
    say("Dry run: nothing was changed.")
    return 0


def parse_options(argv: Optional[Sequence[str]] = None) -> Tuple[Options, argparse.Namespace]:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", nargs="?", default="build", choices=["build", "status", "clean", "verify", "merge-index", "version"],
                        help="build (the default), status, clean, verify (the self-check of an installed SDK), merge-index, "
                             "or version (print the pins and the release tag, as name=value lines for $GITHUB_OUTPUT)")
    parser.add_argument("files", nargs="*", help="merge-index: the index files to join")
    parser.add_argument("--profile", choices=PROFILES, default="official",
                        help="official: PGO and ThinLTO (the fastest to run, a long link); fast: neither (the fallback)")
    parser.add_argument("--cef-version", default="", help="short (158.0.7) or full (158.0.7+g8900448+chromium-158.0.8127.108); "
                        "default: third_party/cef/manifest.toml")
    parser.add_argument("--work-dir", type=Path, default=Options().work_dir, help="where depot_tools, the checkouts and the build live (default ~/sid-cef-build)")
    parser.add_argument("--log-dir", type=Path, help="where the logs go (default: <work-dir>/logs)")
    parser.add_argument("--install-root", type=Path, default=Options().install_root,
                        help="the result goes to <install-root>/<version>-codecs/cef_<os>_<arch> (default ~/sid-shell-cef)")
    parser.add_argument("--index", default=DEFAULT_INDEX, help="CEF's build index, to find the commit and Chromium version of a short version")
    parser.add_argument("--jobs", type=int, help="ninja -j (default: from the memory)")
    parser.add_argument("--thinlto-jobs", help="threads of the ThinLTO link: a number, all, or auto (default: from the memory)")
    parser.add_argument("--low-memory", action="store_true", help="fewer compile jobs and link threads: slower, less swapping")
    parser.add_argument("--no-caffeinate", action="store_true", help="do not keep the machine awake")
    parser.add_argument("--target", help="ninja targets, comma separated (default: cefclient, the one CEF's own distribution is made from)")
    parser.add_argument("--no-pgo", action="store_true", help="official profile without the PGO profile")
    parser.add_argument("--gn-define", action="append", default=[], metavar="NAME=VALUE", help="another GN argument (repeatable)")
    parser.add_argument("--retries", type=int, default=5, help="how many times a network step is repeated (default 5)")
    parser.add_argument("--redo", action="append", default=[], choices=STAGES, help="run this stage again even if it is done (repeatable)")
    parser.add_argument("--only", action="append", default=[], choices=STAGES, help="run only this stage (repeatable)")
    parser.add_argument("--stop-after", default="", choices=[""] + STAGES, help="stop after this stage")
    parser.add_argument("--out", default="index.json", help="merge-index: where to write the joined index")
    parser.add_argument("--dry-run", action="store_true", help="print every step and command, run nothing")
    parser.add_argument("--status", action="store_true", help="where the build is (same as the status command)")
    parser.add_argument("--yes", action="store_true", help="do not ask")
    parser.add_argument("--force", action="store_true", help="go on although a check failed or the settings changed")
    parser.add_argument("--adopt-xcode", action="store_true", help="accept another Xcode than the build folder was made with (compiles everything again)")
    parser.add_argument("--verbose", action="store_true", help="show every line of the commands' output")
    parser.add_argument("--automate-sha256", default="", help="refuse an automate-git.py that does not have this sha256")
    parser.add_argument("--engine-dir", type=Path, help="Sid's engine changes (patches, files, hooks); default: packaging/cef-build/engine")
    parser.add_argument("--skip-check", action="store_true", help="do not run the engine folder's check_patches.py before the download")
    parser.add_argument("--compile-first", action="store_true",
                        help="build Sid's own C++ files before the rest, to find a patch that does not fit in minutes (off: see run_compile_first)")
    args = parser.parse_args(argv)
    if args.status:
        args.command = "status"
    options = Options(
        profile=args.profile, cef_version=args.cef_version, work_dir=args.work_dir.expanduser().resolve(),
        log_dir=args.log_dir.expanduser().resolve() if args.log_dir else None, install_root=args.install_root.expanduser().resolve(),
        index=args.index, jobs=args.jobs, thinlto_jobs=args.thinlto_jobs, low_memory=args.low_memory,
        caffeinate=not args.no_caffeinate, target=args.target, pgo=False if args.no_pgo else None, gn_defines=args.gn_define,
        retries=max(0, args.retries), redo=args.redo, only=args.only, stop_after=args.stop_after, dry_run=args.dry_run,
        yes=args.yes, force=args.force, adopt_xcode=args.adopt_xcode, verbose=args.verbose, automate_sha256=args.automate_sha256,
        engine_dir=args.engine_dir.expanduser().resolve() if args.engine_dir else None, compile_first=args.compile_first,
        skip_check=args.skip_check)
    return options, args


def main(argv: Optional[Sequence[str]] = None) -> int:
    options, args = parse_options(argv)
    if args.command == "clean":
        return command_clean(options.work_dir, options.yes)
    if args.command == "merge-index":
        if not args.files:
            raise SystemExit("merge-index wants the index files to join: build.py merge-index A.json B.json --out index.json")
        return command_merge_index(args.files, args.out)
    if args.command == "status":
        ctx = None
        return show_status(ctx, options.work_dir, options.log_dir or options.work_dir / "logs")
    if args.command == "version":
        host = current_host()
        pins = resolve_pins(options.cef_version or manifest_value("version"), host, options.index, options.install_root)
        print(f"short={pins.short}\nfull={pins.cef_version}\nchromium={pins.chromium}\nbranch={pins.branch}\ncommit={pins.commit}\n"
              f"tag={release_tag(pins)}\nplatform={host.index_key}\narchive={pins.archive_name(host)}")
        return 0
    ctx = make_context(options)
    if args.command == "verify":
        archive = ctx.install_dir / ctx.pins.archive_name(ctx.host)
        return 0 if print_checks(verify_distribution(ctx.sdk_dir, ctx.host, ctx.pins, archive, ctx.out / "args.gn")) else 1
    if options.dry_run:
        return dry_run(ctx)
    try:
        with one_build_at_a_time(options.work_dir):
            return run_pipeline(ctx)
    except Failure as error:
        print(f"\nStopped: {error}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("\nStopped. Run the same command again to go on.", file=sys.stderr)
        return 130


if __name__ == "__main__":
    sys.exit(main())
