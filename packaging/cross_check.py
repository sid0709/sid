#!/usr/bin/env python3
"""Type-checks the Windows and Linux code of Sid from a Mac (or any host), with no Windows or Linux machine.

`cargo check` needs no linker and no CEF SDK when `engine-cef` is built against CEF's documentation
stubs (the `check-only` feature), but a few crates (ring, zstd-sys) compile C in their build scripts, and
a Mac has no C compiler for another system's headers. So for the target being checked:

  windows   the MinGW compiler Homebrew installs (`brew install mingw-w64`) builds those C files for
            `x86_64-pc-windows-gnu`. The `cef` crate picks its Windows bindings by `target_os`, so the
            types that are checked are the real Windows ones.
  linux     there is no cross compiler, and none is needed: a stand-in compiler that only creates the
            object files a build script asks for lets the build scripts finish. `check` never links, so
            nothing is ever run from them.

What this can and cannot tell:
  - It finds type errors, wrong `cfg` gates and missing items in the code of that system: the class of
    mistake that code written on a Mac for another system most often has.
  - It does not link, run or test anything. The real compile, test and package of both systems needs a
    Windows and a Linux machine (the CI workflow that did it, platform.yml, was removed on 2026-12-20).

Usage (from the repository root):

    python3 packaging/cross_check.py                 every check below (several minutes the first time)
    python3 packaging/cross_check.py platform        platform-windows and platform-linux on both targets
    python3 packaging/cross_check.py engine          engine-cef on both targets
    python3 packaging/cross_check.py desktop         desktop for Windows and for Linux (GPUI and the whole tree)
    python3 packaging/cross_check.py --dry-run ...   print the commands and the environment, run nothing

One-time setup: `rustup target add x86_64-pc-windows-gnu x86_64-unknown-linux-gnu`, and MinGW for Windows.
Only the Python standard library is used.
"""
from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Dict, List, Mapping, Optional, Sequence, Tuple

ROOT = Path(__file__).resolve().parents[1]

WINDOWS_TARGET = "x86_64-pc-windows-gnu"
LINUX_TARGET = "x86_64-unknown-linux-gnu"

# The stand-in C compiler: for each call it creates the file named by -o, so that a build script that
# "compiles" and then archives finds what it expects. It answers the few questions cc-rs asks first.
FAKE_CC = """#!/bin/sh
out=""
prev=""
for arg in "$@"; do
  if [ "$prev" = "-o" ]; then out="$arg"; fi
  prev="$arg"
done
case "$*" in
  *-dumpmachine*) echo x86_64-linux-gnu;;
  *--version*|*" -v"*|*-print-*) echo "fake-cc 0.0 (not a compiler)";;
esac
if [ -n "$out" ]; then : > "$out"; fi
exit 0
"""


def target_env_name(target: str) -> str:
    """The suffix cc-rs and cargo give a target's variables: dashes become underscores."""
    return target.replace("-", "_")


def environment(target: str, fake_cc: Optional[Path] = None, mingw: Optional[str] = None,
                base: Optional[Mapping[str, str]] = None) -> Dict[str, str]:
    """The environment of a check for `target`."""
    env = dict(os.environ if base is None else base)
    suffix = target_env_name(target)
    if target == WINDOWS_TARGET:
        gcc = mingw or shutil.which("x86_64-w64-mingw32-gcc")
        if gcc:
            env[f"CC_{suffix}"] = gcc
            env[f"AR_{suffix}"] = str(Path(gcc).with_name("x86_64-w64-mingw32-ar"))
    elif target == LINUX_TARGET and fake_cc is not None:
        env[f"CC_{suffix}"] = str(fake_cc)
        env[f"CXX_{suffix}"] = str(fake_cc)
        env[f"AR_{suffix}"] = "true"
    return env


def cargo_command(package: str, target: str, *, features: Sequence[str] = (), offline: bool = True,
                  tests: bool = False) -> List[str]:
    """`cargo check` of one package for one target."""
    command = ["cargo", "check", "-p", package, "--target", target]
    if tests:
        command.append("--tests")
    if features:
        command += ["--features", ",".join(features)]
    if offline:
        command.append("--offline")
    return command


def checks(which: str) -> List[Tuple[str, str, List[str]]]:
    """(name, target, command) for each check that `which` asks for."""
    platform = [
        ("platform-windows for Windows", WINDOWS_TARGET, cargo_command("platform-windows", WINDOWS_TARGET)),
        ("platform-windows for Windows (MSVC)", "x86_64-pc-windows-msvc",
         cargo_command("platform-windows", "x86_64-pc-windows-msvc")),
        ("platform-linux for Linux", LINUX_TARGET, cargo_command("platform-linux", LINUX_TARGET)),
    ]
    engine = [
        ("engine-cef for Windows", WINDOWS_TARGET,
         cargo_command("engine-cef", WINDOWS_TARGET, features=["check-only"])),
        ("engine-cef for Linux", LINUX_TARGET,
         cargo_command("engine-cef", LINUX_TARGET, features=["check-only"])),
    ]
    desktop_windows = [
        ("desktop for Windows", WINDOWS_TARGET,
         cargo_command("desktop", WINDOWS_TARGET, features=["engine-cef/check-only"], tests=True)),
    ]
    desktop_linux = [
        ("desktop for Linux", LINUX_TARGET,
         cargo_command("desktop", LINUX_TARGET, features=["engine-cef/check-only"], tests=True)),
    ]
    groups = {"platform": platform, "engine": engine, "desktop-windows": desktop_windows,
              "desktop-linux": desktop_linux, "desktop": desktop_windows + desktop_linux,
              "all": platform + engine + desktop_windows + desktop_linux}
    return groups[which]


def describe(env: Mapping[str, str], target: str) -> List[str]:
    """The variables a check sets, for --dry-run."""
    suffix = target_env_name(target)
    return [f"{name}={env[name]}" for name in (f"CC_{suffix}", f"CXX_{suffix}", f"AR_{suffix}") if name in env]


def main(argv: Optional[Sequence[str]] = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("what", nargs="?", default="all", choices=["all", "platform", "engine", "desktop", "desktop-windows", "desktop-linux"])
    parser.add_argument("--dry-run", action="store_true", help="print what would run and run nothing")
    args = parser.parse_args(argv)
    failures = 0
    with tempfile.TemporaryDirectory(prefix="sid-fake-cc-") as folder:
        fake = Path(folder) / "fake-cc.sh"
        fake.write_text(FAKE_CC)
        fake.chmod(0o755)
        for name, target, command in checks(args.what):
            env = environment(target, fake_cc=fake)
            if target == WINDOWS_TARGET and f"CC_{target_env_name(target)}" not in env:
                print(f"skipped  {name}: MinGW is not installed (brew install mingw-w64)")
                continue
            print(f"==> {name}")
            print("    " + " ".join(describe(env, target) + command))
            if args.dry_run:
                continue
            result = subprocess.run(command, cwd=ROOT, env=env)
            if result.returncode != 0:
                failures += 1
                print(f"FAILED   {name}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
