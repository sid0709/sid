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

ROOT = Path(__file__).resolve().parents[2]
MANIFEST = ROOT / "third_party/cef/manifest.toml"
SCRIPT_REVISION = 1
DEFAULT_INDEX = "https://cef-builds.spotifycdn.com/index.json"
DEPOT_TOOLS_URL = "https://chromium.googlesource.com/chromium/tools/depot_tools.git"
AUTOMATE_URL = "https://raw.githubusercontent.com/chromiumembedded/cef/{branch}/tools/automate/automate-git.py"
CHROMIUM_TEXT_URL = "https://chromium.googlesource.com/chromium/src/+/refs/tags/{version}/{path}?format=TEXT"
MARKER = ".sid-cef-build"
GIB = 1024 ** 3
# The stages in order. To add one: put its name here, give it a branch in run_stage (what it does) and describe_stage (what the
# dry run says), and a fingerprint in `fingerprint` if its result depends on settings. Or write a hooks.py (see ENGINE below).
STAGES = ["preflight", "check", "tools", "update", "sync", "engine", "configure", "build", "distrib", "install", "verify"]
# A stage that runs again does not make the stages after it run again, for these (they only look or fetch tools).
NO_CASCADE = ("preflight", "check", "tools")
# Sid's own changes to CEF and Chromium (stream P): patches, new files, headers, a checker and hooks. See the section below.
ENGINE = Path(__file__).resolve().parent / "engine"
# Set for every command of the build; the dry run prints them once, not on each line.
COMMON_ENV = ("DEPOT_TOOLS_UPDATE", "GN_DEFINES", "GN_OUT_CONFIGS", "CEF_ARCHIVE_FORMAT", "DEPOT_TOOLS_WIN_TOOLCHAIN",
              "CEF_INSTALL_SYSROOT")
PROFILES = ("official", "fast")
# What download-cef 3.0.1 writes into the index of CEF's builds: every platform key is required.
INDEX_PLATFORMS = ("macosarm64", "macosx64", "windows64", "windowsarm64", "windows32", "linux64", "linuxarm64", "linuxarm")
# Chromium 158's own floor, used until the checkout (or the network) says otherwise.
FALLBACK_MIN_SDK = "15"
FALLBACK_OFFICIAL_SDK = "27.0"


# ---- The host: which CEF platform this machine builds ------------------------------------------

@dataclass(frozen=True)
class Host:
    os: str            # macos, windows, linux
    arch: str          # arm64, x64
    index_key: str     # the key in CEF's index.json
    sdk_dir: str       # the folder download-cef makes: cef_macos_aarch64
    arch_flag: str     # the flag of automate-git.py and make_distrib.py
    out_name: str      # the out/ folder CEF generates: Release_GN_arm64
    targets: Tuple[str, ...]


def host_for(system: str, machine: str) -> Host:
    """The CEF platform of an OS and a machine name (as platform.system() and platform.machine() say them)."""
    machine = machine.lower()
    arm = machine in ("arm64", "aarch64")
    if machine not in ("arm64", "aarch64", "x86_64", "amd64"):
        raise SystemExit(f"This machine type is not one CEF builds for: {machine}")
    if system == "Darwin":
        return Host("macos", "arm64" if arm else "x64", "macosarm64" if arm else "macosx64",
                    "cef_macos_aarch64" if arm else "cef_macos_x86_64", "--arm64-build" if arm else "--x64-build",
                    "Release_GN_arm64" if arm else "Release_GN_x64", ("cefclient",))
    if system == "Windows":
        return Host("windows", "arm64" if arm else "x64", "windowsarm64" if arm else "windows64",
                    "cef_windows_aarch64" if arm else "cef_windows_x86_64", "--arm64-build" if arm else "--x64-build",
                    "Release_GN_arm64" if arm else "Release_GN_x64", ("cefclient", "bootstrap", "bootstrapc"))
    if system == "Linux":
        return Host("linux", "arm64" if arm else "x64", "linuxarm64" if arm else "linux64",
                    "cef_linux_aarch64" if arm else "cef_linux_x86_64", "--arm64-build" if arm else "--x64-build",
                    "Release_GN_arm64" if arm else "Release_GN_x64", ("cefclient", "chrome_sandbox"))
    raise SystemExit(f"{system} is not a system CEF builds on.")


def current_host() -> Host:
    return host_for(platform.system(), platform.machine())


# ---- Versions: one place, the rest derived -----------------------------------------------------

CEF_VERSION_PATTERN = re.compile(r"^(\d+\.\d+\.\d+)\+g([0-9a-f]+)\+chromium-(\d+\.\d+\.(\d+)\.\d+)$")


@dataclass(frozen=True)
class Pins:
    """What a CEF build is made of. `cef_version` is the full string of CEF's builds."""
    cef_version: str

    def _match(self):
        found = CEF_VERSION_PATTERN.match(self.cef_version)
        if not found:
            raise SystemExit(f"Not a full CEF version (like 158.0.7+g8900448+chromium-158.0.8127.108): {self.cef_version}")
        return found

    @property
    def short(self) -> str:
        return self._match().group(1)

    @property
    def commit(self) -> str:
        return self._match().group(2)

    @property
    def chromium(self) -> str:
        return self._match().group(3)

    @property
    def branch(self) -> str:
        return self._match().group(4)

    def archive_name(self, host: Host) -> str:
        return f"cef_binary_{self.cef_version}_{host.index_key}_minimal.tar.bz2"


def manifest_value(key: str, path: Path = MANIFEST) -> str:
    """The quoted value of `key = "..."` in third_party/cef/manifest.toml."""
    for line in path.read_text().splitlines():
        found = re.match(rf'\s*{re.escape(key)}\s*=\s*"([^"]*)"', line)
        if found:
            return found.group(1)
    raise SystemExit(f"{path} has no {key}.")


def load_json_source(source: str) -> dict:
    """A JSON document from a file path or an http(s) address."""
    if os.path.isfile(source):
        return json.loads(Path(source).read_text())
    request = urllib.request.Request(source, headers={"User-Agent": "sid-cef-build/1"})
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)


def index_entry(index: dict, index_key: str, short_version: str) -> Optional[dict]:
    """The build of CEF `short_version` (158.0.7) for a platform in CEF's index, or None."""
    for version in index.get(index_key, {}).get("versions", []):
        if version.get("cef_version", "").startswith(short_version + "+"):
            return version
    return None


def pins_from_archive_names(install_root: Path, short_version: str) -> Optional[Pins]:
    """The full version, read from the archive.json of an SDK that is already installed (offline fallback)."""
    for archive_json in sorted(install_root.glob(f"{short_version}*/cef_*/archive.json")):
        try:
            name = json.loads(archive_json.read_text())["name"]
        except (OSError, ValueError, KeyError):
            continue
        found = re.match(r"^cef_binary_(.+?)_[a-z0-9]+_minimal\.tar\.bz2$", name)
        if found and CEF_VERSION_PATTERN.match(found.group(1)):
            return Pins(found.group(1))
    return None


def resolve_pins(cef_version: str, host: Host, index_source: str, install_root: Path, say=print) -> Pins:
    """The full version to build. A full string is taken as it is; a short one (158.0.7) is looked up in CEF's
    index, and, when the index cannot be read, in an SDK of that version that is already installed."""
    if CEF_VERSION_PATTERN.match(cef_version):
        return Pins(cef_version)
    short = cef_version.split("+")[0]
    if not re.match(r"^\d+\.\d+\.\d+$", short):
        raise SystemExit(f"Not a CEF version: {cef_version}")
    try:
        entry = index_entry(load_json_source(index_source), host.index_key, short)
        if entry is not None:
            return Pins(entry["cef_version"])
        say(f"CEF's index has no {short} build for {host.index_key}; looking for an installed copy.")
    except (OSError, ValueError, urllib.error.URLError) as error:
        say(f"Could not read the CEF index ({error}); looking for an installed copy.")
    known = pins_from_archive_names(install_root, short)
    if known is None:
        raise SystemExit(f"CEF {short} was not found in {index_source} or under {install_root}. Give the full version "
                         f"with --cef-version (like {short}+g<commit>+chromium-<version>).")
    return known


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


# ---- Parsing what the system says --------------------------------------------------------------

def parse_xcode_version(text: str) -> Tuple[str, str]:
    """("27.2", "27B52") from the output of `xcodebuild -version`, or ("", "")."""
    version = re.search(r"Xcode\s+([\d.]+)", text)
    build = re.search(r"Build version\s+(\w+)", text)
    return (version.group(1) if version else "", build.group(1) if build else "")


def parse_vm_stat(text: str) -> Optional[float]:
    """The bytes the Mac can give a program without swapping (free, inactive and speculative pages)."""
    page = re.search(r"page size of (\d+) bytes", text)
    if not page:
        return None
    pages = 0
    for label in ("Pages free", "Pages inactive", "Pages speculative"):
        found = re.search(rf"{label}:\s+(\d+)", text)
        if found:
            pages += int(found.group(1))
    return float(pages * int(page.group(1)))


def parse_swapusage(text: str) -> Optional[Tuple[float, float]]:
    """(total, used) in bytes from `sysctl vm.swapusage` (… total = 9216.00M  used = 8338.12M …)."""
    found = re.search(r"total = ([\d.]+)([MG]).*?used = ([\d.]+)([MG])", text)
    if not found:
        return None
    unit = {"M": 1024 ** 2, "G": 1024 ** 3}
    return float(found.group(1)) * unit[found.group(2)], float(found.group(3)) * unit[found.group(4)]


def version_tuple(text: str) -> Tuple[int, ...]:
    return tuple(int(part) for part in re.findall(r"\d+", text))


def parse_gni_string(text: str, name: str) -> Optional[str]:
    """The value of `name = "..."` in a .gni file (the first one)."""
    found = re.search(rf'^\s*{re.escape(name)}\s*=\s*"([^"]*)"', text, re.MULTILINE)
    return found.group(1) if found else None


def parse_ninja_progress(line: str) -> Optional[Tuple[int, int]]:
    """(done, total) from a ninja status line such as `[1234/45678] CXX obj/...`."""
    found = re.match(r"^\[(\d+)/(\d+)\]", line)
    return (int(found.group(1)), int(found.group(2))) if found else None


def human_seconds(seconds: float) -> str:
    seconds = int(max(0, seconds))
    hours, rest = divmod(seconds, 3600)
    minutes, secs = divmod(rest, 60)
    if hours:
        return f"{hours}h{minutes:02d}m"
    if minutes:
        return f"{minutes}m{secs:02d}s"
    return f"{secs}s"


def run_capture(argv: Sequence[str], timeout: int = 20) -> str:
    try:
        result = subprocess.run(list(argv), stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                universal_newlines=True, timeout=timeout)
        return result.stdout.strip()
    except (OSError, subprocess.TimeoutExpired):
        return ""


def system_memory() -> Tuple[float, Optional[float], Optional[Tuple[float, float]]]:
    """(total bytes, bytes available without swapping, (swap total, swap used)); the last two may be None."""
    system = platform.system()
    if system == "Darwin":
        total = float(int(run_capture(["sysctl", "-n", "hw.memsize"]) or 0))
        return total, parse_vm_stat(run_capture(["vm_stat"])), parse_swapusage(run_capture(["sysctl", "vm.swapusage"]))
    if system == "Linux":
        try:
            info = {line.split(":")[0]: int(line.split()[1]) * 1024 for line in Path("/proc/meminfo").read_text().splitlines()
                    if len(line.split()) >= 2}
            swap = (float(info.get("SwapTotal", 0)), float(info.get("SwapTotal", 0) - info.get("SwapFree", 0)))
            return float(info["MemTotal"]), float(info.get("MemAvailable", 0)), swap
        except (OSError, KeyError, ValueError):
            return 0.0, None, None
    if system == "Windows":
        try:
            import ctypes

            class Status(ctypes.Structure):
                _fields_ = [("length", ctypes.c_ulong), ("load", ctypes.c_ulong), ("total", ctypes.c_ulonglong),
                            ("avail", ctypes.c_ulonglong), ("totalpage", ctypes.c_ulonglong),
                            ("availpage", ctypes.c_ulonglong), ("totalvirt", ctypes.c_ulonglong),
                            ("availvirt", ctypes.c_ulonglong), ("extended", ctypes.c_ulonglong)]
            status = Status()
            status.length = ctypes.sizeof(Status)
            ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status))  # type: ignore[attr-defined]
            return float(status.total), float(status.avail), None
        except Exception:
            return 0.0, None, None
    return 0.0, None, None


# ---- The context: paths, versions, GN arguments ------------------------------------------------

@dataclass
class Options:
    profile: str = "official"
    cef_version: str = ""
    work_dir: Path = Path.home() / "sid-cef-build"
    log_dir: Optional[Path] = None
    install_root: Path = Path.home() / "sid-shell-cef"
    index: str = DEFAULT_INDEX
    jobs: Optional[int] = None
    thinlto_jobs: Optional[str] = None
    low_memory: bool = False
    caffeinate: bool = True
    target: Optional[str] = None
    pgo: Optional[bool] = None
    gn_defines: List[str] = field(default_factory=list)
    retries: int = 5
    redo: List[str] = field(default_factory=list)
    only: List[str] = field(default_factory=list)
    stop_after: str = ""
    dry_run: bool = False
    yes: bool = False
    force: bool = False
    adopt_xcode: bool = False
    verbose: bool = False
    automate_sha256: str = ""
    engine_dir: Optional[Path] = None
    compile_first: bool = False
    skip_check: bool = False


@dataclass
class Context:
    options: Options
    host: Host
    pins: Pins
    resources: Resources
    gn: Dict[str, str]
    pgo: bool

    @property
    def work(self) -> Path:
        return self.options.work_dir

    @property
    def engine(self) -> Path:
        """Where Sid's own changes to CEF and Chromium are (packaging/cef-build/engine unless --engine-dir)."""
        return self.options.engine_dir or ENGINE

    @property
    def depot_tools(self) -> Path:
        return self.work / "depot_tools"

    @property
    def automate(self) -> Path:
        return self.work / "automate-git.py"

    @property
    def chromium_dir(self) -> Path:
        return self.work / "chromium"

    @property
    def src(self) -> Path:
        return self.work / "chromium" / "src"

    @property
    def cef_src(self) -> Path:
        return self.src / "cef"

    @property
    def out(self) -> Path:
        return self.src / "out" / self.host.out_name

    @property
    def logs(self) -> Path:
        return self.options.log_dir or (self.work / "logs")

    @property
    def distrib_dir(self) -> Path:
        return self.work / "distrib"

    @property
    def state_file(self) -> Path:
        return self.work / "state.json"

    @property
    def install_dir(self) -> Path:
        return self.options.install_root / f"{self.pins.short}-codecs"

    @property
    def sdk_dir(self) -> Path:
        return self.install_dir / self.host.sdk_dir

    @property
    def targets(self) -> Tuple[str, ...]:
        if self.options.target:
            return tuple(self.options.target.split(","))
        return self.host.targets

    def environment(self) -> Dict[str, str]:
        """What every command of the build gets on top of the environment: depot_tools on PATH, CEF's GN settings,
        and, for git, a faster unpack of Chromium's one big pack (the reference app's note of 2026-11-03)."""
        env = {
            "PATH": str(self.depot_tools) + os.pathsep + os.environ.get("PATH", ""),
            "DEPOT_TOOLS_UPDATE": "0",
            "GN_DEFINES": format_gn_defines(self.gn),
            "GN_OUT_CONFIGS": self.host.out_name,
            "CEF_ARCHIVE_FORMAT": "tar.bz2",
        }
        if self.host.os == "windows":
            env["DEPOT_TOOLS_WIN_TOOLCHAIN"] = "0"
        if self.host.os == "linux":
            env["CEF_INSTALL_SYSROOT"] = "arm64" if self.host.arch == "arm64" else "amd64"
        env.update({
            "GIT_CONFIG_COUNT": "4",
            "GIT_CONFIG_KEY_0": "fetch.negotiationAlgorithm", "GIT_CONFIG_VALUE_0": "noop",
            "GIT_CONFIG_KEY_1": "pack.threads", "GIT_CONFIG_VALUE_1": str(self.resources.cores),
            "GIT_CONFIG_KEY_2": "pack.windowMemory", "GIT_CONFIG_VALUE_2": "1g",
            "GIT_CONFIG_KEY_3": "feature.manyFiles", "GIT_CONFIG_VALUE_3": "true",
        })
        return env


@dataclass
class Step:
    """One command of a stage."""
    stage: str
    label: str
    argv: List[str]
    cwd: Path
    env: Dict[str, str] = field(default_factory=dict)
    retries: int = 0

    def shown(self, full: bool = True) -> str:
        """The command as a shell line. Without `full`, the settings every command shares (print_plan shows them
        once) are left out."""
        parts = [f"cd {shlex.quote(str(self.cwd))} &&"]
        for key, value in self.env.items():
            if not full and (key in COMMON_ENV or key.startswith("GIT_CONFIG_")):
                continue
            if key == "PATH":
                continue
            parts.append(f"{key}={shlex.quote(value)}")
        parts.append(" ".join(shlex.quote(part) for part in self.argv))
        return " ".join(parts)


def autoninja_name(host: Host) -> str:
    return "autoninja.bat" if host.os == "windows" else "autoninja"


def gclient_name(host: Host) -> str:
    return "gclient.bat" if host.os == "windows" else "gclient"


def stage_steps(ctx: Context, stage: str) -> List[Step]:
    """The commands of a stage, without running them. Stages that are Python code here (the thinlto edit, the
    layout of the install) have no command."""
    options, host, pins = ctx.options, ctx.host, ctx.pins
    env = ctx.environment()
    python = sys.executable
    if stage == "check":
        checker = ctx.engine / "check_patches.py"
        if not checker.is_file() or not sid_patches(ctx.engine, host):
            return []
        return [Step(stage, "do Sid's patches fit this CEF and Chromium (nothing is downloaded but public source files)?",
                     [python, str(checker), "--cef-version", pins.cef_version, "--system", host.os], ctx.engine)]
    if stage == "tools":
        steps: List[Step] = []
        if not ctx.depot_tools.exists():
            steps.append(Step(stage, "depot_tools", ["git", "clone", DEPOT_TOOLS_URL, str(ctx.depot_tools)], ctx.work, retries=options.retries))
        # depot_tools must unpack its own Python once ("python3_bin_reldir.txt not found" otherwise, seen at `gn gen`). The
        # script ends with a gsutil/luci-auth step that fails without Google credentials: only the Python marker matters.
        marker = ctx.depot_tools / "python3_bin_reldir.txt"
        if not marker.is_file():
            steps.append(Step(stage, "depot_tools bootstrap (its own Python)",
                              ["sh", "-c", f"B='{ctx.depot_tools / 'ensure_bootstrap'}'; if [ -x \"$B\" ]; then \"$B\"; fi; "
                               f"[ -f '{marker}' ] || [ ! -x \"$B\" ]"], ctx.work, retries=1))
        return steps
    if stage == "update":
        argv = [python, str(ctx.automate), f"--download-dir={ctx.work}", f"--depot-tools-dir={ctx.depot_tools}",
                f"--branch={pins.branch}", f"--checkout={pins.commit}", host.arch_flag, "--no-debug-build",
                "--no-chromium-history", "--force-config", "--no-build", "--no-distrib"]
        if ctx.pgo:
            argv.insert(argv.index("--force-config"), "--with-pgo-profiles")
        return [Step(stage, "CEF and Chromium at the pinned versions", argv, ctx.work, env, retries=options.retries)]
    if stage == "sync":
        return [
            Step(stage, "Chromium's dependencies", [gclient_name(host), "sync", "--nohooks", "--no-history", "-j", str(ctx.resources.cores)],
                 ctx.chromium_dir, env, retries=options.retries),
            Step(stage, "Chromium's hooks (toolchain, PGO profile)", [gclient_name(host), "runhooks"], ctx.chromium_dir, env,
                 retries=options.retries),
        ]
    if stage == "configure":
        return [Step(stage, "CEF's patches and the GN files", [python, "tools/gclient_hook.py"], ctx.cef_src, env)]
    if stage == "build":
        argv = [autoninja_name(host), "-j", str(ctx.resources.jobs), "-C", str(ctx.out.relative_to(ctx.src)), *ctx.targets]
        return [Step(stage, "ninja", argv, ctx.src, env)]
    if stage == "distrib":
        argv = [python, "make_distrib.py", f"--output-dir={ctx.distrib_dir}", "--ninja-build", host.arch_flag,
                "--minimal", "--no-symbols", "--no-docs"]
        return [Step(stage, "CEF's minimal distribution", argv, ctx.cef_src / "tools", env)]
    return []


# ---- Preflight ---------------------------------------------------------------------------------

@dataclass
class Check:
    level: str    # ok, warn, fail, info
    text: str
    advice: str = ""


def disk_need_gib(profile: str, host: Host, continuing: bool) -> int:
    if host.os != "macos":
        return 100 if profile == "fast" else 120
    base = 150 if profile == "official" else 110
    return base


def preflight_checks(ctx: Context, offline: bool = False) -> List[Check]:
    """The things that must be true before hours are spent. Pure of side effects except for reading the system."""
    options, host = ctx.options, ctx.host
    checks: List[Check] = []

    def add(level: str, text: str, advice: str = "") -> None:
        checks.append(Check(level, text, advice))

    if host.os == "macos":
        add("ok" if host.arch == "arm64" else "info", f"macOS {platform.mac_ver()[0]} on {platform.machine()}")
        xcode_text = run_capture(["xcodebuild", "-version"])
        xcode, build = parse_xcode_version(xcode_text)
        if not xcode:
            add("fail", "Xcode is not installed or not selected", "Install Xcode, run it once, then: sudo xcode-select -s /Applications/Xcode.app")
        else:
            sdk = run_capture(["xcrun", "--sdk", "macosx", "--show-sdk-version"])
            minimum, official, where = mac_sdk_requirements(ctx.pins.chromium, ctx.src, offline)
            selected = run_capture(["xcode-select", "-p"]) or "?"
            detail = (f"Xcode {xcode} ({build}) at {selected}, macOS SDK {sdk or '?'}; "
                      f"Chromium {ctx.pins.chromium} needs SDK {minimum} or newer ({where})")
            if sdk and version_tuple(sdk) < version_tuple(minimum):
                add("fail", detail, f"Update Xcode: Chromium {ctx.pins.chromium} does not build with an SDK older than {minimum}.")
            else:
                add("ok", detail)
                if sdk and version_tuple(sdk) > version_tuple(official):
                    add("info", f"Chromium's bots use SDK {official}; yours is newer, which usually builds (warnings are not errors here)")
            if not compiler_works():
                add("fail", "The Xcode compiler does not run", "Accept the license once: sudo xcodebuild -license accept")
        if shutil.which("caffeinate"):
            add("ok", "caffeinate is there: the Mac stays awake while the build runs")
        elif options.caffeinate:
            add("warn", "caffeinate is missing, so the Mac may sleep during the build")
    elif host.os == "windows":
        add("ok" if host.arch == "x64" else "info", f"Windows {platform.release()} on {platform.machine()}")
        add("info", "Needs Visual Studio 2026 (18.0 or newer) with Desktop development with C++ and MFC/ATL, the Windows 11 SDK "
                    "and its Debugging Tools, long paths turned on, an NTFS disk (Chromium 158's docs/windows_build_instructions.md; not checked here)")
        if not shutil.which("vswhere") and not Path(r"C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe").exists():
            add("warn", "vswhere was not found: Visual Studio may not be installed")
    else:
        add("ok", f"Linux {platform.release()} on {platform.machine()}")
        add("info", "Needs Ubuntu 22.04 or like it with the packages of build/install-build-deps.sh (sudo; run it yourself once) "
                    "and gcc/clang headers for the sysroot download (Chromium 158's docs/linux/build_instructions.md; not checked here)")
    for tool in ("git",) + (("python3",) if host.os != "windows" else ()):
        if not shutil.which(tool):
            add("fail", f"{tool} is missing")
    if sys.version_info < (3, 9):
        add("fail", f"Python {platform.python_version()} is too old; this script needs 3.9 or newer")
    if host.os != "windows" and shutil.which("pgrep"):
        running = run_capture(["pgrep", "-fl", r"autoninja|ninja -|siso|automate-git|gclient"])
        mine = [line for line in running.splitlines() if "pgrep" not in line and str(os.getpid()) != line.split(" ")[0]]
        if mine:
            add("fail", "A build or sync is already running (" + mine[0][:70] + ")", "Wait for it or stop it, then run this again.")
    if " " in str(ctx.work):
        add("fail", f"The work folder has a space in its path: {ctx.work}", "Chromium's tools break on spaces: use --work-dir with another path.")
    for risky in ("Desktop", "Documents"):
        if (Path.home() / risky) in ctx.work.parents:
            add("warn", f"{ctx.work} is inside ~/{risky}, which iCloud may sync or evict files from", "Use a folder directly under your home folder.")
    # Disk.
    probe = ctx.work if ctx.work.exists() else nearest_existing(ctx.work)
    free_gib = shutil.disk_usage(probe).free / GIB
    continuing = (ctx.src / "chrome" / "VERSION").is_file()
    need = disk_need_gib(options.profile, host, continuing)
    if free_gib >= need:
        add("ok", f"{free_gib:,.0f} GiB free for the build ({need} GiB is what a build from nothing needs at its peak, the link)")
    elif continuing:
        add("warn", f"{free_gib:,.0f} GiB free, below the {need} GiB of a build from nothing", "A checkout is already there, so this goes on; the link needs up to 50 GiB at the end.")
    else:
        add("fail", f"{free_gib:,.0f} GiB free: the {options.profile} build needs about {need} GiB", "Free some space (Time Machine snapshots and ~/Library/Caches hold more than they show).")
    install_probe = nearest_existing(options.install_root)
    if shutil.disk_usage(install_probe).free < 2 * GIB:
        add("fail", f"Less than 2 GiB free where the result goes ({options.install_root})")
    # Memory.
    total, available, swap = system_memory()
    total_gb = total / GIB
    if total_gb and total_gb < 12:
        add("fail", f"{total_gb:.0f} GB of memory is too little to build Chromium")
    elif total_gb and total_gb < 32:
        add("warn", f"{total_gb:.0f} GB of memory: it builds, slowly, with the plan below. {ctx.resources.cores} cores",
            "Close other apps while it runs. If the link is killed, run again with --profile fast.")
    elif total_gb:
        add("ok", f"{total_gb:.0f} GB of memory")
    if available is not None:
        add("info", f"{available / GIB:.1f} GB can be used without swapping right now")
    if swap and swap[0] and swap[1] / swap[0] > 0.8:
        add("warn", f"The swap file is {swap[1] / swap[0]:.0%} full ({swap[1] / GIB:.1f} of {swap[0] / GIB:.1f} GB)", "Quit big apps or restart first: a compile that swaps from the start takes twice as long.")
    for note in ctx.resources.notes:
        add("info", note)
    add("info", f"plan: ninja -j {ctx.resources.jobs}"
        + (f", ThinLTO link threads {ctx.resources.thinlto_jobs}" if ctx.resources.thinlto_jobs else "")
        + (f", link pool {ctx.resources.link_pool}" if ctx.resources.link_pool else ""))
    if host.os == "macos" and "Battery Power" in run_capture(["pmset", "-g", "batt"]):
        add("warn", "The Mac is on battery power", "Plug it in: the build takes many hours.")
    if not offline:
        for url in ("https://chromium.googlesource.com/", "https://cef-builds.spotifycdn.com/index.json",
                    "https://raw.githubusercontent.com/chromiumembedded/cef/master/README.md", "https://storage.googleapis.com/"):
            if not reachable(url):
                add("warn", f"Could not reach {url}", "A sync needs it; check the connection.")
    return checks


def nearest_existing(path: Path) -> Path:
    for candidate in [path, *path.parents]:
        if candidate.exists():
            return candidate
    return Path("/")


def reachable(url: str) -> bool:
    try:
        request = urllib.request.Request(url, headers={"User-Agent": "sid-cef-build/1", "Range": "bytes=0-0"})
        with urllib.request.urlopen(request, timeout=15):
            return True
    except urllib.error.HTTPError:
        return True  # the server answered
    except (OSError, urllib.error.URLError):
        return False


def compiler_works() -> bool:
    """A one-line C program through Xcode's clang: it fails until the Xcode license is accepted."""
    with tempfile.TemporaryDirectory() as folder:
        source = Path(folder) / "t.c"
        source.write_text("int main(void) { return 0; }\n")
        result = subprocess.run(["xcrun", "clang", "-c", str(source), "-o", str(Path(folder) / "t.o")],
                                stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        return result.returncode == 0


def mac_sdk_requirements(chromium_version: str, src: Path, offline: bool) -> Tuple[str, str, str]:
    """(the least macOS SDK, the one Chromium's bots use, where that was read) for a Chromium version: from the
    checkout when there is one, else Chromium's source over the network, else the built-in floor."""
    texts: Dict[str, Optional[str]] = {}
    for path in ("build/config/mac/mac_sdk_overrides.gni", "build/config/mac/mac_sdk.gni"):
        local = src / path
        text: Optional[str] = None
        if local.is_file():
            text = local.read_text(errors="replace")
        elif not offline:
            text = fetch_chromium_text(chromium_version, path)
        texts[path] = text
    minimum = parse_gni_string(texts["build/config/mac/mac_sdk_overrides.gni"] or "", "mac_sdk_min")
    official = parse_gni_string(texts["build/config/mac/mac_sdk.gni"] or "", "mac_sdk_official_version")
    where = "from Chromium's own build files" if minimum and official else "built-in default"
    return minimum or FALLBACK_MIN_SDK, official or FALLBACK_OFFICIAL_SDK, where


def fetch_chromium_text(version: str, path: str) -> Optional[str]:
    """A text file of Chromium's source at a release tag, from googlesource (it serves base64 with ?format=TEXT)."""
    url = CHROMIUM_TEXT_URL.format(version=version, path=path)
    try:
        request = urllib.request.Request(url, headers={"User-Agent": "sid-cef-build/1"})
        with urllib.request.urlopen(request, timeout=30) as response:
            return base64.b64decode(response.read()).decode("utf-8", errors="replace")
    except (OSError, ValueError, urllib.error.URLError):
        return None


# ---- State -------------------------------------------------------------------------------------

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


# ---- Running commands --------------------------------------------------------------------------

class Failure(Exception):
    pass


def run_step(ctx: Context, step: Step, log_path: Path, say=print) -> None:
    """Runs one command with its output going to a log (and a heartbeat to the console), retrying a step that
    is marked retryable (network) after a pause. Stops the whole process group on Ctrl-C."""
    attempts = step.retries + 1
    for attempt in range(1, attempts + 1):
        label = step.label + (f" (attempt {attempt} of {attempts})" if attempts > 1 and attempt > 1 else "")
        say(f"==> {step.stage}: {label}")
        say(f"    {step.shown()}")
        status = execute(ctx, step, log_path, say)
        if status == 0:
            return
        if attempt < attempts:
            say(f"    failed with status {status}; trying again in 30 seconds (the step continues where it stopped)")
            time.sleep(30)
    raise Failure(f"{step.stage}: {step.label} failed (see {log_path})")


def execute(ctx: Context, step: Step, log_path: Path, say) -> int:
    log_path.parent.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ)
    env.update(step.env)
    argv = list(step.argv)
    if platform.system() == "Windows" and argv and argv[0].endswith(".bat"):
        argv = ["cmd", "/c", *argv]
    creation = {}
    if platform.system() == "Windows":
        creation["creationflags"] = subprocess.CREATE_NEW_PROCESS_GROUP  # type: ignore[attr-defined]
    else:
        creation["start_new_session"] = True
    started = time.time()
    last_beat = started
    tail: List[str] = []
    progress: Optional[Tuple[int, int]] = None
    try:
        process = subprocess.Popen(argv, cwd=str(step.cwd), env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                   stderr=subprocess.STDOUT, universal_newlines=True, bufsize=1, errors="replace", **creation)
    except OSError as error:
        say(f"    could not start {argv[0]}: {error}")
        return 127
    try:
        with log_path.open("a", encoding="utf-8", errors="replace") as log:
            log.write(f"\n==== {time.strftime('%Y-%m-%d %H:%M:%S')} {step.shown()}\n")
            assert process.stdout is not None
            for line in process.stdout:
                log.write(line)
                log.flush()
                text = line.rstrip("\n")
                tail.append(text)
                del tail[:-40]
                found = parse_ninja_progress(text)
                if found:
                    progress = found
                interesting = ctx.options.verbose or re.search(r"\b(error|FAILED|Traceback|fatal)\b", text, re.IGNORECASE)
                if interesting:
                    say("    " + text[:200])
                now = time.time()
                if now - last_beat >= 60:
                    last_beat = now
                    if progress:
                        done, total = progress
                        rate = (now - started) / max(done, 1)
                        say(f"    [{done:,}/{total:,}] {done / total:.0%}  {human_seconds(now - started)} elapsed, "
                            f"about {human_seconds(rate * (total - done))} left (rough)")
                    else:
                        say(f"    still running, {human_seconds(now - started)} elapsed: {text[:100]}")
        status = process.wait()
    except KeyboardInterrupt:
        stop_group(process)
        raise
    finally:
        if process.stdout is not None:
            process.stdout.close()
    if status != 0:
        say("    last output:")
        for line in tail[-12:]:
            say("      " + line[:200])
    return status


def stop_group(process: "subprocess.Popen") -> None:
    try:
        if platform.system() == "Windows":
            process.terminate()
        else:
            os.killpg(process.pid, signal.SIGTERM)
        process.wait(timeout=30)
    except Exception:
        try:
            process.kill()
        except Exception:
            pass


def start_caffeinate(say) -> Optional["subprocess.Popen"]:
    """Keeps the Mac awake for as long as this script runs (caffeinate exits when its watched process does)."""
    if platform.system() != "Darwin" or not shutil.which("caffeinate"):
        return None
    say("caffeinate -i -m: the Mac will not sleep while the build runs")
    return subprocess.Popen(["caffeinate", "-i", "-m", "-w", str(os.getpid())], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


# ---- Local edits to Chromium's build files and the checkout ------------------------------------

def apply_thinlto_jobs(ctx: Context, say=print) -> str:
    """Sets the ThinLTO link's thread count (or puts Chromium's `all` back). Returns what happened."""
    path = ctx.src / "build/config/compiler/BUILD.gn"
    if not path.is_file():
        return "missing"
    text = path.read_text()
    new, result = thinlto_patch_text(text, ctx.resources.thinlto_jobs if ctx.options.profile == "official" else None)
    if result in ("set", "restored"):
        path.write_text(new)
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


# ---- distrib → install ------------------------------------------------------------------------

def sha1_file(path: Path) -> str:
    digest = hashlib.sha1()
    with path.open("rb") as file:
        for chunk in iter(lambda: file.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def find_distribution(ctx: Context) -> Tuple[Path, Path]:
    """(the archive, the unpacked folder) make_distrib wrote for the pinned version."""
    name = ctx.pins.archive_name(ctx.host)
    archive = ctx.distrib_dir / name
    if not archive.is_file():
        raise Failure(f"make_distrib did not write {archive}. Look in {ctx.distrib_dir} and the distrib log.")
    return archive, ctx.distrib_dir / name[: -len(".tar.bz2")]


def layout_like_download_cef(extracted: Path, target: Path, host_os: str) -> None:
    """The renames download-cef 3.0.1 makes after it unpacks a CEF archive (`extract_target_archive`): Release
    becomes the folder, on Windows and Linux Resources/* joins it, and the cmake files, headers, libcef_dll and
    CREDITS.html come in; the rest is left behind."""
    if target.exists():
        shutil.rmtree(target)
    os.rename(extracted / "Release", target)
    if host_os != "macos":
        for entry in sorted((extracted / "Resources").iterdir()):
            os.rename(entry, target / entry.name)
    for name in ("CMakeLists.txt", "cmake", "include", "libcef_dll", "CREDITS.html"):
        os.rename(extracted / name, target / name)


def safe_extract(archive: Path, destination: Path) -> None:
    """Unpacks a .tar.bz2 of ours, refusing a member that would land outside the destination."""
    with tarfile.open(archive, "r:bz2") as tar:
        root = destination.resolve()
        for member in tar.getmembers():
            if not (destination / member.name).resolve().is_relative_to(root):
                raise Failure(f"The archive has a member outside its folder: {member.name}")
        tar.extractall(destination)


def archive_json_text(name: str, sha1: str) -> str:
    """What download-cef writes as archive.json (serde's pretty JSON of its CefFile)."""
    return json.dumps({"type": "minimal", "name": name, "sha1": sha1}, indent=2)


def index_document(host: Host, pins: Pins, name: str, sha1: str, size: int, when: Optional[str] = None) -> dict:
    """An index.json with this build as the only entry of its platform, in the schema of CEF's own index (every
    platform key present, because download-cef requires them)."""
    document: Dict[str, dict] = {key: {"versions": []} for key in INDEX_PLATFORMS}
    document[host.index_key]["versions"].append({
        "type": "minimal",
        "cef_version": pins.cef_version,
        "chromium_version": pins.chromium,
        "channel": "stable",
        "files": [{"type": "minimal", "name": name, "sha1": sha1, "size": size,
                   "last_modified": when or time.strftime("%Y-%m-%dT%H:%M:%S.000Z", time.gmtime())}],
    })
    return document


def merge_index_documents(documents: Sequence[dict]) -> dict:
    """One index from several (one per platform): the versions of each platform are joined, a version once."""
    merged: Dict[str, dict] = {key: {"versions": []} for key in INDEX_PLATFORMS}
    for document in documents:
        for key, platform_entry in document.items():
            if key not in merged:
                merged[key] = {"versions": []}
            seen = {version["cef_version"] for version in merged[key]["versions"]}
            for version in platform_entry.get("versions", []):
                if version["cef_version"] not in seen:
                    merged[key]["versions"].append(version)
                    seen.add(version["cef_version"])
    return merged


def do_install(ctx: Context, say=print) -> Path:
    archive, _ = find_distribution(ctx)
    sha1 = sha1_file(archive)
    install = ctx.install_dir
    install.mkdir(parents=True, exist_ok=True)
    temporary = install / ".unpack"
    if temporary.exists():
        shutil.rmtree(temporary)
    temporary.mkdir()
    try:
        say(f"    unpacking {archive.name}")
        safe_extract(archive, temporary)
        extracted = temporary / archive.name[: -len(".tar.bz2")]
        if not extracted.is_dir():
            raise Failure(f"{archive.name} does not hold a folder of that name.")
        for name in ("LICENSE.txt", "README.txt"):
            if (extracted / name).is_file():
                shutil.copy2(extracted / name, install / f"CEF-{name}")
        target = ctx.sdk_dir
        layout_like_download_cef(extracted, target, ctx.host.os)
    finally:
        shutil.rmtree(temporary, ignore_errors=True)
    (target / "archive.json").write_text(archive_json_text(archive.name, sha1))
    kept = install / archive.name
    if kept.exists():
        kept.unlink()
    shutil.copy2(archive, kept)
    size = kept.stat().st_size
    fragment = install / f"index-{ctx.host.index_key}.json"
    fragment.write_text(json.dumps(index_document(ctx.host, ctx.pins, archive.name, sha1, size), indent=2) + "\n")
    (install / "sid-build.json").write_text(json.dumps(build_record(ctx, archive.name, sha1), indent=2, sort_keys=True) + "\n")
    say(f"    installed {target}")
    say(f"    CEF_PATH={target}")
    return target


def build_record(ctx: Context, archive_name: str, sha1: str) -> dict:
    """What a build was made with, kept beside the SDK (and published with it)."""
    return {
        "script_revision": SCRIPT_REVISION,
        "cef_version": ctx.pins.cef_version,
        "chromium": ctx.pins.chromium,
        "platform": ctx.host.index_key,
        "profile": ctx.options.profile,
        "pgo": ctx.pgo,
        "gn_args": ctx.gn,
        "thinlto_jobs": ctx.resources.thinlto_jobs,
        "ninja_jobs": ctx.resources.jobs,
        "archive": archive_name,
        "sha1": sha1,
        "codecs": {"h264": True, "aac": True, "widevine_cdm": False},
        "engine": engine_summary(ctx),
        "built": time.strftime("%Y-%m-%dT%H:%M:%S%z"),
        "tools": {"python": platform.python_version(), "xcode": run_capture(["xcodebuild", "-version"]).replace("\n", ", ")
                  if platform.system() == "Darwin" else ""},
    }


# ---- The self-check ----------------------------------------------------------------------------

# Strings that exist in FFmpeg only when its H.264 and AAC decoders are compiled in. CEF's own builds
# (checked on CEF 158.0.7 from Spotify's CDN) hold none of them; the descriptions of codecs ("H.264 / AVC") are in
# both, so they are no evidence. A static hint only: Settings > About > Media codecs is the real test.
H264_MARKERS = (b"nal_length_size", b"is_avc")
AAC_MARKERS = (b"dual_mono_mode",)


def scan_markers(binary: Path, needles: Sequence[bytes]) -> Dict[bytes, bool]:
    found: Dict[bytes, bool] = {}
    with binary.open("rb") as file:
        with mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as data:
            for needle in needles:
                found[needle] = data.find(needle) != -1
    return found


def main_binary(sdk: Path, host: Host) -> Optional[Path]:
    candidates = {
        "macos": [sdk / "Chromium Embedded Framework.framework" / "Chromium Embedded Framework",
                  sdk / "Release" / "Chromium Embedded Framework.framework" / "Chromium Embedded Framework"],
        "windows": [sdk / "libcef.dll", sdk / "Release" / "libcef.dll"],
        "linux": [sdk / "libcef.so", sdk / "Release" / "libcef.so"],
    }[host.os]
    return next((path for path in candidates if path.is_file()), None)


def verify_distribution(sdk: Path, host: Host, pins: Pins, archive: Optional[Path] = None, args_gn: Optional[Path] = None) -> List[Check]:
    """The checks after a build, on the installed SDK: layout, version, codecs configured and (as a hint) compiled in."""
    checks: List[Check] = []

    def add(level: str, text: str, advice: str = "") -> None:
        checks.append(Check(level, text, advice))

    for name in ("archive.json", "CMakeLists.txt", "CREDITS.html", "include", "libcef_dll", "cmake"):
        add("ok" if (sdk / name).exists() else "fail", f"{name} {'is there' if (sdk / name).exists() else 'is missing'}")
    try:
        record = json.loads((sdk / "archive.json").read_text())
        good = (record.get("type") == "minimal" and record.get("name", "").startswith(f"cef_binary_{pins.short}+")
                and re.fullmatch(r"[0-9a-f]{40}", record.get("sha1", "")) is not None)
        add("ok" if good else "fail", f"archive.json names {record.get('name')} (sha1 {record.get('sha1', '')[:10]}…)")
        if archive is not None and archive.is_file():
            same = sha1_file(archive) == record.get("sha1")
            add("ok" if same else "fail", "the sha1 in archive.json is the archive's own" if same else "the sha1 in archive.json is not the archive's")
    except (OSError, ValueError):
        add("fail", "archive.json cannot be read")
    header = sdk / "include" / "cef_version.h"
    if header.is_file():
        found = re.search(r'#define CEF_VERSION "([^"]+)"', header.read_text(errors="replace"))
        same = bool(found) and found.group(1) == pins.cef_version
        add("ok" if same else "fail", f"include/cef_version.h says {found.group(1) if found else '?'}" + ("" if same else f", not {pins.cef_version}"))
    binary = main_binary(sdk, host)
    if binary is None:
        add("fail", "the engine library is missing (Chromium Embedded Framework / libcef)")
    else:
        size_mb = binary.stat().st_size / 1e6
        add("ok" if size_mb > 100 else "fail", f"{binary.name} is {size_mb:,.0f} MB")
        if host.os == "macos":
            try:
                with (sdk / "Chromium Embedded Framework.framework" / "Resources" / "Info.plist").open("rb") as file:
                    info = plistlib.load(file)
                short = info.get("CFBundleShortVersionString", "")
                add("ok" if short.startswith(pins.short) else "fail", f"the framework says version {short}")
            except (OSError, ValueError, plistlib.InvalidFileException):
                add("fail", "the framework's Info.plist cannot be read")
        for label, markers in (("H.264", H264_MARKERS), ("AAC", AAC_MARKERS)):
            hits = scan_markers(binary, markers)
            if all(hits.values()):
                add("ok", f"{label} decoder strings are in the library (a hint, not a test)")
            else:
                add("warn", f"no {label} decoder strings in the library", "A stock CEF build looks like this. If the GN arguments below are right, the strings may "
                    "differ in this FFmpeg: settle it with Settings > About > Media codecs in Sid.")
    if args_gn is not None:
        if args_gn.is_file():
            text = args_gn.read_text(errors="replace")
            proprietary = re.search(r"^\s*proprietary_codecs\s*=\s*true\s*$", text, re.MULTILINE) is not None
            branding = re.search(r'^\s*ffmpeg_branding\s*=\s*"Chrome"\s*$', text, re.MULTILINE) is not None
            add("ok" if proprietary and branding else "fail", "args.gn has proprietary_codecs=true and ffmpeg_branding=\"Chrome\""
                if proprietary and branding else "args.gn does not have proprietary_codecs=true and ffmpeg_branding=\"Chrome\"")
        else:
            add("info", f"{args_gn} is not there to read the GN arguments from")
    return checks


def print_checks(checks: Sequence[Check], say=print) -> bool:
    """Prints a check list; True when nothing failed."""
    marks = {"ok": "  ok  ", "warn": " warn ", "fail": " FAIL ", "info": " info "}
    for check in checks:
        say(f"[{marks[check.level]}] {check.text}")
        if check.advice and check.level in ("warn", "fail"):
            say(f"         {check.advice}")
    return not any(check.level == "fail" for check in checks)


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
            restored, result = thinlto_patch_text(path.read_text(), None)
            if result == "restored":
                path.write_text(restored)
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
    parser.add_argument("--no-caffeinate", action="store_true", help="do not keep the Mac awake")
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
        return run_pipeline(ctx)
    except Failure as error:
        print(f"\nStopped: {error}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("\nStopped. Run the same command again to go on.", file=sys.stderr)
        return 130


if __name__ == "__main__":
    sys.exit(main())
