"""Making the context and saying what a run would do (split out of build.py)."""

from __future__ import annotations

import os
import shlex

from cefbuild_config import COMMON_ENV, GIB
from cefbuild_host import current_host, manifest_value, resolve_pins
from cefbuild_gn import format_gn_defines, gn_args, plan_resources
from cefbuild_system import system_memory
from cefbuild_engine_files import registered_name, sid_patches, sid_source_files
from cefbuild_context import Context, Options, stage_steps
from cefbuild_edits import automate_url
from cefbuild_engine import engine_summary


# ---- The pipeline ------------------------------------------------------------------------------

def make_context(options: Options, say=print) -> Context:
    host = current_host()
    pins = resolve_pins(options.cef_version or manifest_value("version"), host, options.index, options.install_root, say)
    cores = os.cpu_count() or 4
    total, _, _ = system_memory()
    memory_gb = total / GIB if total else 16.0
    resources = plan_resources(cores, memory_gb, options.profile, options.low_memory, options.jobs, options.thinlto_jobs)
    pgo = options.pgo if options.pgo is not None else options.profile == "official"
    gn = gn_args(options.profile, host, resources, pgo, options.gn_defines)
    return Context(options, host, pins, resources, gn, pgo)


def print_plan(ctx: Context, say=print) -> None:
    say(f"CEF {ctx.pins.cef_version}")
    say(f"  Chromium {ctx.pins.chromium}, CEF branch {ctx.pins.branch}, commit {ctx.pins.commit}")
    say(f"  platform {ctx.host.index_key} ({ctx.host.sdk_dir}), profile {ctx.options.profile}, PGO {'on' if ctx.pgo else 'off'}")
    say(f"  work folder {ctx.work}")
    say(f"  result      {ctx.sdk_dir}")
    say(f"  GN_DEFINES  {format_gn_defines(ctx.gn)}")
    say(f"  GN_OUT_CONFIGS {ctx.host.out_name}; targets {' '.join(ctx.targets)}")
    summary = engine_summary(ctx)
    if summary is None:
        say(f"  Sid's engine changes: none ({ctx.engine} has no patches or files)")
    else:
        say(f"  Sid's engine changes: revision {summary['revision'] or '?'}, {len(summary['patches'])} patches, {summary['files']} files ({ctx.engine})")
    if ctx.options.profile == "official":
        link = f"ThinLTO link threads {ctx.resources.thinlto_jobs or 'all (Chromium default)'}"
    else:
        link = "no LTO" + (f", link pool {ctx.resources.link_pool}" if ctx.resources.link_pool else "")
    say(f"  ninja -j {ctx.resources.jobs}; {link}")
    say("  every command below runs with: depot_tools first on PATH, "
        + ", ".join(f"{key}={shlex.quote(value)}" for key, value in ctx.environment().items()
                    if key in COMMON_ENV and key != "GN_DEFINES"))
    say("  and git told (GIT_CONFIG_*) to unpack Chromium's big pack on every core")


def describe_stage(ctx: Context, stage: str, say=print) -> None:
    """The dry run's account of a stage: its commands and its Python steps."""
    say(f"[{stage}]")
    if stage == "preflight":
        say("    checks of the machine (disk, memory, Xcode and its SDK against Chromium's, tools, network); nothing is changed")
    elif stage == "check":
        steps = stage_steps(ctx, stage)
        for step in steps:
            say(f"    {step.shown(full=False)}")
        if not steps:
            say("    nothing to check: Sid has no patches, or there is no check_patches.py in the engine folder")
        say("    (before anything big is downloaded; --skip-check leaves it out)")
    elif stage == "engine":
        patches = sid_patches(ctx.engine, ctx.host)
        files = sid_source_files(ctx.engine, ctx.host)
        say("    take back Sid's patches that changed since they went in, copy Sid's files into chromium/src,")
        say("    put Sid's patches in CEF's patch list (chromium/src/cef/patch/patch.cfg) after CEF's own")
        say(f"    now: {len(patches)} patches ({', '.join(registered_name(k, n) for k, n, _ in patches) or 'none'}), {len(files)} files")
    elif stage == "tools":
        if not ctx.depot_tools.exists():
            for step in stage_steps(ctx, stage):
                say(f"    {step.shown(full=False)}")
        else:
            say(f"    depot_tools is already in {ctx.depot_tools}")
        say(f"    download {automate_url(ctx.pins)} to {ctx.automate} (sha256 recorded)")
    elif stage == "configure":
        say("    put Chromium's own ThinLTO thread setting back, so that CEF's patcher sees the file as it expects")
        for step in stage_steps(ctx, stage):
            say(f"    {step.shown(full=False)}")
        say(f"    then set the ThinLTO link threads to {ctx.resources.thinlto_jobs} in build/config/compiler/BUILD.gn"
            if ctx.options.profile == "official" and ctx.resources.thinlto_jobs else "    (no ThinLTO thread limit to set)")
        say(f"    gn gen out/{ctx.host.out_name}  (only after that edit)")
    elif stage == "build":
        if ctx.options.compile_first:
            say("    first: compile Sid's own C++ files and the files its patches change (their targets are found in build.ninja)")
        for step in stage_steps(ctx, stage):
            say(f"    {step.shown(full=False)}")
    elif stage == "install":
        say(f"    unpack {ctx.pins.archive_name(ctx.host)} from {ctx.distrib_dir}, lay it out as download-cef does, write archive.json,")
        say(f"    index-{ctx.host.index_key}.json and sid-build.json under {ctx.install_dir}")
    elif stage == "verify":
        say(f"    the self-check of {ctx.sdk_dir}: layout, archive.json, version, codec strings, args.gn")
    else:
        if stage == "update":
            say("    remove an unfinished Chromium download if there is one")
        for step in stage_steps(ctx, stage):
            say(f"    {step.shown(full=False)}")
