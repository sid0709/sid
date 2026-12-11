"""GN arguments, the resource plan and the ThinLTO edit (split out of build.py)."""

from __future__ import annotations

import re
from dataclasses import dataclass
from typing import Dict, List, Optional, Sequence, Tuple

from cefbuild_config import PROFILES
from cefbuild_host import Host


# ---- GN arguments and the resource plan --------------------------------------------------------

@dataclass(frozen=True)
class Resources:
    cores: int
    memory_gb: float
    jobs: int                     # ninja -j
    thinlto_jobs: Optional[int]   # None: leave Chromium's "all"
    link_pool: Optional[int]      # concurrent_links of a build without LTO
    notes: Tuple[str, ...] = ()


def plan_resources(cores: int, memory_gb: float, profile: str, low_memory: bool = False,
                   jobs: Optional[int] = None, thinlto_jobs: Optional[str] = None) -> Resources:
    """Ninja's -j, the ThinLTO link's threads and (without LTO) the link pool, from the cores and the memory.

    Rules of thumb, not measurements (docs/cef-codecs.md): a compile of Blink takes about 2 GB, so the jobs are
    (memory - 4 GB) / 2, at most cores + 2; Chromium reserves 10 GB and gives a ThinLTO link 20 GB on a Mac, so
    on 16 GB the link runs alone and each of its threads may take about 2.5 GB."""
    notes: List[str] = []
    auto_jobs = min(cores + 2, max(2, int((memory_gb - 4) // 2)))
    if low_memory:
        auto_jobs = max(2, min(4, int(memory_gb // 4)))
        notes.append("--low-memory: fewer compile jobs and fewer link threads")
    chosen_jobs = jobs if jobs else auto_jobs
    link_threads: Optional[int] = None
    if profile == "official":
        if thinlto_jobs and thinlto_jobs != "auto":
            link_threads = None if thinlto_jobs == "all" else max(1, int(thinlto_jobs))
        elif memory_gb < 48:
            link_threads = max(2, min(cores, int((memory_gb - 6) // 2.5)))
            if low_memory:
                link_threads = max(2, link_threads // 2)
            notes.append(f"{memory_gb:.0f} GB of memory: the ThinLTO link is limited to {link_threads} threads "
                         "(Chromium's own setting is all of them)")
    pool: Optional[int] = None
    if profile == "fast":
        pool = max(1, int((memory_gb - 6) // 6))
    return Resources(cores, memory_gb, chosen_jobs, link_threads, pool, tuple(notes))


def gn_args(profile: str, host: Host, resources: Resources, pgo: bool = True,
            extra: Sequence[str] = ()) -> Dict[str, str]:
    """The GN arguments of a profile, as an ordered mapping. CEF adds its own (is_component_build=false, the
    CPU, the required Widevine hooks) and turns Chromium's field-trial test config off in an official build."""
    args: Dict[str, str] = {}
    if profile == "official":
        args["is_official_build"] = "true"
        args["chrome_pgo_phase"] = "2" if pgo else "0"
        args["use_thin_lto"] = "true"
    elif profile == "fast":
        # A build that is not official keeps Chromium's debug checks and its test field trials on; this embedder
        # aborts at launch with the first and cannot find its helper apps with the second (the reference app's
        # notes of 2026-11-03 and 2026-11-04).
        args["is_official_build"] = "false"
        args["disable_fieldtrial_testing_config"] = "true"
        args["chrome_pgo_phase"] = "0"
        args["use_thin_lto"] = "false"
        if resources.link_pool:
            args["concurrent_links"] = str(resources.link_pool)
    else:
        raise SystemExit(f"Unknown profile {profile!r}: use one of {', '.join(PROFILES)}.")
    args["is_debug"] = "false"
    args["dcheck_always_on"] = "false"
    args["proprietary_codecs"] = "true"
    args["ffmpeg_branding"] = "Chrome"
    args["symbol_level"] = "0"
    args["blink_symbol_level"] = "0"
    args["v8_symbol_level"] = "0"
    # A newer SDK than the one Chromium's bots use brings new warnings; hours into a build is no time to meet them.
    args["treat_warnings_as_errors"] = "false"
    # depot_tools builds with Siso unless told not to, and refuses an output folder that Ninja has touched.
    args["use_siso"] = "false"
    if host.os == "macos":
        args["enable_dsyms"] = "false"
    if host.os == "linux":
        args["use_sysroot"] = "true"
    for item in extra:
        key, _, value = item.partition("=")
        if not key or not _:
            raise SystemExit(f"--gn-define wants name=value, not {item!r}")
        args[key.strip()] = value.strip()
    return args


def format_gn_defines(args: Dict[str, str]) -> str:
    return " ".join(f"{key}={value}" for key, value in args.items())


THINLTO_LINE = 'ldflags += [ "-Wl,--thinlto-jobs=all" ]'


def thinlto_patch_text(text: str, jobs: Optional[int]) -> Tuple[str, str]:
    """Chromium 158 hard-codes `-Wl,--thinlto-jobs=all` for the ThinLTO link (there is no GN argument for it).
    This sets the thread count in the text of build/config/compiler/BUILD.gn, or puts `all` back when `jobs` is None.
    Returns (new text, what happened: "set", "restored", "unchanged" or "missing")."""
    pattern = re.compile(r'ldflags \+= \[ "-Wl,--thinlto-jobs=(all|\d+)" \]')
    found = pattern.findall(text)
    if len(found) != 1:
        return text, "missing"
    wanted = "all" if jobs is None else str(jobs)
    if found[0] == wanted:
        return text, "unchanged"
    replacement = f'ldflags += [ "-Wl,--thinlto-jobs={wanted}" ]'
    return pattern.sub(replacement, text, count=1), ("restored" if jobs is None else "set")
