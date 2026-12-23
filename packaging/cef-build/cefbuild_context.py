"""The context of a run: options, paths, versions, GN arguments, and the commands of each stage (split out of build.py)."""

from __future__ import annotations

import os
import shlex
import sys
from dataclasses import dataclass, field
from pathlib import Path
from typing import Dict, List, Optional, Tuple

from cefbuild_config import COMMON_ENV, DEFAULT_INDEX, DEPOT_TOOLS_URL, ENGINE
from cefbuild_host import Host, Pins
from cefbuild_gn import Resources, format_gn_defines
from cefbuild_engine_files import sid_patches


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
        git = [
            ("fetch.negotiationAlgorithm", "noop"),
            ("pack.threads", str(self.resources.cores)),
            ("pack.windowMemory", "1g"),
            ("feature.manyFiles", "true"),
        ]
        if self.host.os == "windows":
            # Git for Windows rewrites line endings unless told not to: CEF's patches then do not apply, and
            # depot_tools' shell scripts do not run.
            git += [("core.autocrlf", "false"), ("core.longpaths", "true")]
        env["GIT_CONFIG_COUNT"] = str(len(git))
        for index, (key, value) in enumerate(git):
            env[f"GIT_CONFIG_KEY_{index}"] = key
            env[f"GIT_CONFIG_VALUE_{index}"] = value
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
            # Windows' Git has to keep depot_tools' line endings from the clone on.
            steps.append(Step(stage, "depot_tools", ["git", "clone", DEPOT_TOOLS_URL, str(ctx.depot_tools)], ctx.work,
                              env if host.os == "windows" else {}, retries=options.retries))
        # depot_tools must unpack its own Python once ("python3_bin_reldir.txt not found" otherwise, seen at `gn gen`). The
        # script ends with a gsutil/luci-auth step that fails without Google credentials: only the Python marker matters.
        marker = ctx.depot_tools / "python3_bin_reldir.txt"
        if not marker.is_file():
            if host.os == "windows":
                # On Windows depot_tools sets up its Python with this script, which ensure_bootstrap leaves to it.
                argv, extra = [str(ctx.depot_tools / "bootstrap" / "win_tools.bat")], env
            else:
                argv, extra = ["sh", "-c", f"B='{ctx.depot_tools / 'ensure_bootstrap'}'; if [ -x \"$B\" ]; then \"$B\"; fi; "
                               f"[ -f '{marker}' ] || [ ! -x \"$B\" ]"], {}
            steps.append(Step(stage, "depot_tools bootstrap (its own Python)", argv, ctx.work, extra, retries=1))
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
