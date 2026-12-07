#!/usr/bin/env python3
"""Builds Sid's Linux packages from the folder `python3 packaging/build.py` writes on Linux.

    python3 packaging/linux/build_linux.py appimage    SID-linux-<arch>.AppImage
    python3 packaging/linux/build_linux.py deb         SID-linux-<arch>.deb
    python3 packaging/linux/build_linux.py rpm         SID-linux-<arch>.rpm
    python3 packaging/linux/build_linux.py flatpak     SID-linux-<arch>.flatpak
    python3 packaging/linux/build_linux.py all         all four

The folder to package is target/SID-linux (the sid executable, libcef.so and the rest of the CEF
runtime, locales/, the CEF licence files and the .sid-package marker). The files are written to
target/dist/<version>/, the folder build.py puts the archives in; when that folder has a
SHA256SUMS, it is written again so that it lists the new files.

Tools, none of which this script downloads:
  appimage  appimagetool (on PATH, or APPIMAGETOOL=/path, or --appimagetool)
  deb, rpm  nfpm         (on PATH, or NFPM=/path, or --nfpm)
  flatpak   flatpak-builder and flatpak, with the Flathub remote configured
Signing: after each package, the GPG hook of packaging/sign.py (stream C) is called when that file
has one and its environment variables are set; an unsigned build is never an error.

`--dry-run` prints every step and every file it would write, and writes nothing; it works on any
system and without the tools or the folder to package.

Python 3.9 or newer, standard library only.
"""
from __future__ import annotations

import argparse
import datetime
import hashlib
import importlib.util
import json
import os
import platform
import re
import shutil
import stat
import subprocess
import sys
import tempfile
from pathlib import Path
from string import Template
from typing import NamedTuple
from xml.sax.saxutils import quoteattr

# The parts live in sibling modules; the folder goes on sys.path so that they import when this file is loaded
# by path and not only when it is run from its own folder.
sys.path.insert(0, str(Path(__file__).resolve().parent))
from build_linux_config import (  # noqa: E402,F401
    APPARMOR_PROFILE, APPIMAGE_ARCH, APPRUN_FILE, APP_ID, ARCHITECTURES, BINARY, DEFAULT_MAINTAINER,
    DESKTOP_FILE, DESKTOP_ID, EXTENSIONS, FLATHUB_REPO, FLATPAK_ARCH, FLATPAK_BRANCH, FLATPAK_DIR,
    FLATPAK_LAUNCHER, FLATPAK_MANIFEST, HERE, ICON_DIR, ICON_SIZES, INSTALL_DIR, METAINFO_FILE, NFPM_ARCH,
    NFPM_TEMPLATE, PACKAGE_MARKER, REPOSITORY_URL, REQUIRED_FILES, ROOT, SCRIPTS_DIR, TARGETS, TOOLS,
)
from build_linux_libraries import (  # noqa: E402,F401
    DEB_PROVIDES, LIBRARIES, Library, dependencies,
)
from build_linux_names import (  # noqa: E402,F401
    artifact_arch, artifact_name, check_version, read_workspace_version, release_date, sha256, target_dir,
    workspace_version,
)
from build_linux_source import (  # noqa: E402,F401
    PackagedFile, check_source, mode_for, source_files, source_warnings,
)
from build_linux_appimage import (  # noqa: E402,F401
    _RELEASES, appimage_desktop_entry, appimagetool_command, appimagetool_environment, rewrite_releases,
    stage_appdir,
)
from build_linux_nfpm import (  # noqa: E402,F401
    _entry, nfpm_command, nfpm_contents, render_nfpm, yaml_list, yaml_text,
)
from build_linux_flatpak import (  # noqa: E402,F401
    _PATH_LINE, flatpak_builder_command, flatpak_bundle_command, render_flatpak_manifest,
)
from build_linux_tools import (  # noqa: E402,F401
    find_tool, install_hint, require_tool,
)


def _load_build_module():
    """packaging/build.py as a module, or None. Loaded by path: `import build` could find another one."""
    path = ROOT / "packaging" / "build.py"
    try:
        spec = importlib.util.spec_from_file_location("sid_packaging_build", path)
        if spec is None or spec.loader is None:
            return None
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module
    except Exception:  # a broken or missing build.py must not stop a Linux package
        return None


def write_checksums(folder: Path) -> None:
    """Rewrites SHA256SUMS for every file in the folder, as packaging/build.py does.

    A signature made for the old checksums no longer fits, so SHA256SUMS.sig is removed: sign again.
    """
    module = _load_build_module()
    writer = getattr(module, "write_checksums", None)
    if callable(writer):
        writer(folder)
        return
    lines = [
        f"{sha256(archive)}  {archive.name}"
        for archive in sorted(folder.iterdir())
        if archive.is_file() and archive.name not in ("SHA256SUMS", "SHA256SUMS.sig")
    ]
    (folder / "SHA256SUMS").write_text("\n".join(lines) + "\n")
    (folder / "SHA256SUMS.sig").unlink(missing_ok=True)


# ---- Signing (stream C's packaging/sign.py) ----------------------------------------------------

# The function of packaging/sign.py that makes GPG detached signatures for Linux files. It is called
# with a list of paths, decides from its own environment variables whether there is a key to sign
# with, and says whether it signed. Change this name when C's function has another one.
SIGN_FUNCTION = "sign_gpg"


def load_sign_module():
    """packaging/sign.py as a module, or None when it is not there."""
    path = ROOT / "packaging" / "sign.py"
    if not path.is_file():
        return None
    spec = importlib.util.spec_from_file_location("sid_packaging_sign", path)
    if spec is None or spec.loader is None:
        return None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def sign_files(paths: list[Path], module=None) -> str:
    """Signs the files with the GPG hook of packaging/sign.py and says what happened.

    An unsigned build is never an error: without the hook, or without a key, this only says so.
    The result is one line to print.
    """
    if module is None:
        try:
            module = load_sign_module()
        except Exception as error:  # a broken sign.py must not stop an unsigned build
            return f"not signed: packaging/sign.py could not be loaded ({error})"
    if module is None:
        return "not signed: packaging/sign.py does not exist yet"
    hook = getattr(module, SIGN_FUNCTION, None)
    if not callable(hook):
        return f"not signed: packaging/sign.py has no {SIGN_FUNCTION}() function"
    signed = hook([str(path) for path in paths])
    return "signed" if signed else "not signed: no GPG key is set up (see docs/windows-linux.md)"


# ---- Plans and builds --------------------------------------------------------------------------


def plan(target: str, *, source: Path, version: str, arch: str, output_dir: Path, sign: bool,
         tools: dict[str, str] | None = None, appstream: bool = True) -> list[str]:
    """What building one target does, as lines to print (the whole of --dry-run). Writes nothing."""
    tools = tools or {}
    name = artifact_name(target, arch)
    output = output_dir / name
    files = source_files(source) if source.is_dir() else []
    count = f"{len(files)} files" if files else "folder not present here"
    lines = [f"== {target}: {output}", f"   from {source} ({count}), version {version}, for {artifact_arch(arch)}"]
    if target == "appimage":
        tool = find_tool("appimagetool", tools.get("appimagetool"))
        arch_name = APPIMAGE_ARCH[artifact_arch(arch)]
        lines += [
            f"   stage a temporary AppDir: usr/lib/sid (the folder without chrome-sandbox), usr/bin/{BINARY},"
            f" AppRun, {DESKTOP_ID}, icons {', '.join(str(size) for size in ICON_SIZES)}, the metainfo with its release",
            "   " + " ".join(f"{key}={value}" for key, value in
                             (("ARCH", arch_name), ("APPIMAGE_EXTRACT_AND_RUN", "1")))
            + " " + " ".join(appimagetool_command(tool, Path("<AppDir>"), Path(f"<temp>/{name}"), appstream=appstream)),
        ]
    elif target in ("deb", "rpm"):
        tool = find_tool("nfpm", tools.get("nfpm"))
        lines += [
            f"   fill {NFPM_TEMPLATE.name} into a temporary nfpm.yaml: {len(files) or 'all'} files under {INSTALL_DIR},"
            f" /usr/bin/{BINARY} -> {INSTALL_DIR}/{BINARY}, the desktop file, icons, metainfo and AppArmor profile;"
            f" chrome-sandbox mode 04755 root:root",
            f"   {len(dependencies(target, required=True))} dependencies,"
            f" {len(dependencies(target, required=False))} recommends",
            "   " + " ".join(nfpm_command(tool, target, Path("<temp>/nfpm.yaml"), Path(f"<temp>/{name}"))),
        ]
    elif target == "flatpak":
        builder = find_tool("flatpak-builder", tools.get("flatpak-builder"))
        lines += [
            f"   copy the manifest ({FLATPAK_MANIFEST.name}), the launcher and a metainfo with its release to a"
            " temporary folder; `path:` entries become absolute",
            "   " + " ".join(flatpak_builder_command(builder, Path(f"<temp>/{FLATPAK_MANIFEST.name}"),
                                                      Path("<temp>/build"), Path("<temp>/repo"), arch)),
            "   " + " ".join(flatpak_bundle_command("flatpak", Path("<temp>/repo"), Path(f"<temp>/{name}"), arch)),
        ]
    else:
        raise ValueError(f"Unknown target {target!r}.")
    if sign:
        lines.append(f"   sign {name} with packaging/sign.py ({SIGN_FUNCTION}) when it is set up")
    lines.append(f"   copy it to {output_dir}; rewrite {output_dir / 'SHA256SUMS'} when that file exists")
    return lines


def finish(artifact: Path, output_dir: Path, *, sign: bool) -> Path:
    """Moves a built package to the output folder, signs it, and refreshes SHA256SUMS when there is one."""
    output_dir.mkdir(parents=True, exist_ok=True)
    destination = output_dir / artifact.name
    if destination.exists():
        destination.unlink()
    shutil.move(str(artifact), str(destination))
    if sign:
        print(f"{destination.name}: {sign_files([destination])}")
    if (output_dir / "SHA256SUMS").is_file():
        write_checksums(output_dir)
    return destination


def build_appimage(*, source: Path, version: str, arch: str, output_dir: Path, tool: str, sign: bool,
                   appstream: bool) -> Path:
    tool = require_tool("appimagetool", tool)
    with tempfile.TemporaryDirectory(prefix="sid-appimage-") as work:
        appdir = Path(work) / "Sid.AppDir"
        stage_appdir(source, appdir, version=version, date=release_date())
        output = Path(work) / artifact_name("appimage", arch)
        subprocess.run(appimagetool_command(tool, appdir, output, appstream=appstream),
                       check=True, env=appimagetool_environment(arch))
        output.chmod(output.stat().st_mode | stat.S_IXUSR | stat.S_IXGRP | stat.S_IXOTH)
        return finish(output, output_dir, sign=sign)


def build_nfpm(fmt: str, *, source: Path, version: str, arch: str, output_dir: Path, tool: str,
               sign: bool) -> Path:
    tool = require_tool("nfpm", tool)
    with tempfile.TemporaryDirectory(prefix=f"sid-{fmt}-") as work:
        metainfo = Path(work) / f"{APP_ID}.metainfo.xml"
        metainfo.write_text(rewrite_releases(METAINFO_FILE.read_text(encoding="utf-8"), version, release_date()),
                            encoding="utf-8")
        contents = nfpm_contents(source.resolve(), source_files(source), metainfo=metainfo)
        config = Path(work) / "nfpm.yaml"
        config.write_text(render_nfpm(fmt, version=version, arch=arch, contents=contents), encoding="utf-8")
        output = Path(work) / artifact_name(fmt, arch)
        subprocess.run(nfpm_command(tool, fmt, config, output), check=True)
        return finish(output, output_dir, sign=sign)


def build_flatpak(*, source: Path, version: str, arch: str, output_dir: Path, tool: str, sign: bool) -> Path:
    builder = require_tool("flatpak-builder", tool)
    flatpak = require_tool("flatpak-builder", "flatpak")
    with tempfile.TemporaryDirectory(prefix="sid-flatpak-") as work:
        folder = Path(work)
        shutil.copy2(FLATPAK_LAUNCHER, folder / FLATPAK_LAUNCHER.name)
        (folder / f"{APP_ID}.metainfo.xml").write_text(
            rewrite_releases(METAINFO_FILE.read_text(encoding="utf-8"), version, release_date()), encoding="utf-8")
        manifest = folder / FLATPAK_MANIFEST.name
        manifest.write_text(render_flatpak_manifest(
            FLATPAK_MANIFEST.read_text(encoding="utf-8"), FLATPAK_DIR, source.resolve()), encoding="utf-8")
        repo = folder / "repo"
        subprocess.run(flatpak_builder_command(builder, manifest, folder / "build", repo, arch), check=True)
        output = folder / artifact_name("flatpak", arch)
        subprocess.run(flatpak_bundle_command(flatpak, repo, output, arch), check=True)
        return finish(output, output_dir, sign=sign)


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("target", choices=[*TARGETS, "all"], help="what to build")
    parser.add_argument("--source", type=Path, help="the folder to package (default: target/SID-linux)")
    parser.add_argument("--version", help="the release version (default: the workspace version)")
    parser.add_argument("--arch", help="x86_64 or arm64 (default: this machine's)")
    parser.add_argument("--output-dir", type=Path, help="where the packages go (default: target/dist/<version>)")
    parser.add_argument("--dry-run", action="store_true", help="print what would be done and write nothing")
    parser.add_argument("--no-sign", action="store_true", help="do not call the signing hook, whatever is set up")
    parser.add_argument("--appimagetool", help="the appimagetool command (default: $APPIMAGETOOL or appimagetool)")
    parser.add_argument("--nfpm", help="the nfpm command (default: $NFPM or nfpm)")
    parser.add_argument("--flatpak-builder", help="the flatpak-builder command (default: $FLATPAK_BUILDER or flatpak-builder)")
    parser.add_argument("--no-appstream", action="store_true",
                        help="let appimagetool skip its AppStream validation (it needs appstreamcli)")
    args = parser.parse_args(argv)

    try:
        version = check_version(args.version or read_workspace_version())
        arch = artifact_arch(args.arch or platform.machine())
    except ValueError as error:
        parser.error(str(error))
    source = (args.source or target_dir() / "SID-linux").resolve()
    output_dir = (args.output_dir or target_dir() / "dist" / version).resolve()
    targets = TARGETS if args.target == "all" else (args.target,)
    tools = {"appimagetool": args.appimagetool, "nfpm": args.nfpm, "flatpak-builder": args.flatpak_builder}
    sign = not args.no_sign
    if args.dry_run:
        for target in targets:
            print("\n".join(plan(target, source=source, version=version, arch=arch, output_dir=output_dir, sign=sign,
                                 tools=tools, appstream=not args.no_appstream)))
        return 0
    problems = check_source(source)
    if problems:
        raise SystemExit("\n".join(problems))
    for warning in source_warnings(source, version):
        print(f"warning: {warning}", file=sys.stderr)
    for target in targets:
        if target == "appimage":
            destination = build_appimage(source=source, version=version, arch=arch, output_dir=output_dir,
                                         tool=find_tool("appimagetool", tools["appimagetool"]), sign=sign,
                                         appstream=not args.no_appstream)
        elif target == "flatpak":
            destination = build_flatpak(source=source, version=version, arch=arch, output_dir=output_dir,
                                        tool=find_tool("flatpak-builder", tools["flatpak-builder"]), sign=sign)
        else:
            destination = build_nfpm(target, source=source, version=version, arch=arch, output_dir=output_dir,
                                     tool=find_tool("nfpm", tools["nfpm"]), sign=sign)
        print(destination)
    return 0


if __name__ == "__main__":
    sys.exit(main())
