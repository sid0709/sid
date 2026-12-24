#!/usr/bin/env python3
"""Makes SID-windows-<arch>-setup.exe: the program people download to install Sid on Windows.

    python packaging/windows/build_setup.py              from target/dist/<version>/SID-windows-<arch>.zip
    python packaging/windows/build_setup.py --dry-run    say what would be done

It builds crates/windows-setup with the C runtime inside (so it starts on any PC), gives it Sid's icon and version,
appends the release zip the app itself updates from (packaging/setup_payload.py), signs it through packaging/sign.py
when that is set up for signing, and writes SHA256SUMS again. It is built on the release PC, never in CI: it carries a
whole browser.
"""
from __future__ import annotations

import argparse
import os
import platform
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(ROOT / "packaging"))

import brand_exe  # noqa: E402
import setup_payload  # noqa: E402
import sidwin_common as common  # noqa: E402


def setup_name(arch: str) -> str:
    return f"SID-windows-{common.ARTIFACT_ARCH[arch]}-setup.exe"


def stub_dir() -> Path:
    """A target folder of its own: the flag that puts the runtime inside would rebuild everything in the usual one."""
    return common.target_dir() / "setup-stub"


def build_stub() -> Path:
    env = dict(os.environ, RUSTFLAGS="-C target-feature=+crt-static")
    subprocess.run(["cargo", "build", "--locked", "--release", "-p", "windows-setup", "--target-dir", str(stub_dir())],
                   cwd=ROOT, env=env, check=True)
    return stub_dir() / "release/sid-setup.exe"


def build(*, archive: Path, version: str, arch: str, output_dir: Path, sign: bool = True, stub: Path | None = None) -> Path:
    """The setup program in `output_dir`, carrying `archive`."""
    if not archive.is_file():
        raise SystemExit(f"{archive} is missing: build Sid first (packaging/build.py)")
    stub = stub or build_stub()
    name = setup_name(arch)
    output_dir.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output_dir) as temp:
        program = Path(temp) / name
        shutil.copy2(stub, program)
        # Before the zip goes in: a resource update rewrites the file and would drop what follows the program.
        brand_exe.update_resources(program, icons=brand_exe.load_icon_images(), version_info=brand_exe.build_version_info(
            version=version, original_name=name, kind="app", description="Sid Setup"))
        setup_payload.append(program, archive)
        print(common.sign_files([program]) if sign else "not signed (--no-sign)")
        destination = output_dir / name
        program.replace(destination)
    if (output_dir / "SHA256SUMS").is_file():
        common.write_checksums(output_dir)
    return destination


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--zip", type=Path, help="the release zip to carry (default: in target/dist/<version>)")
    parser.add_argument("--version", help="the release version (default: the workspace version)")
    parser.add_argument("--arch", help="x64 or arm64 (default: this machine's)")
    parser.add_argument("--output-dir", type=Path, help="where the setup program goes (default: target/dist/<version>)")
    parser.add_argument("--dry-run", action="store_true", help="print what would be done and write nothing")
    parser.add_argument("--no-sign", action="store_true", help="do not call the signing hook, whatever is set up")
    args = parser.parse_args(argv)

    version = args.version or common.read_workspace_version()
    try:
        arch = common.wix_arch(args.arch or platform.machine())
    except ValueError as error:
        parser.error(str(error))
    output_dir = (args.output_dir or common.target_dir() / "dist" / version).resolve()
    archive = (args.zip or output_dir / f"SID-windows-{common.ARTIFACT_ARCH[arch]}.zip").resolve()
    if args.dry_run:
        print(f"build crates/windows-setup into {stub_dir()}\n"
              f"give it Sid's icon and version {version}, append {archive}\n"
              f"write {output_dir / setup_name(arch)}" + ("" if args.no_sign else " and sign it") +
              f"\nwrite {output_dir / 'SHA256SUMS'} again when it is there")
        return 0
    print(build(archive=archive, version=version, arch=arch, output_dir=output_dir, sign=not args.no_sign))
    return 0


if __name__ == "__main__":
    sys.exit(main())
