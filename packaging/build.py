#!/usr/bin/env python3
"""Build SID for the host desktop OS and package its Chromium runtime."""
import argparse
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[1]
FRAMEWORK = "Chromium Embedded Framework.framework"


def cargo(*args):
    return subprocess.run(["cargo", *args], cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True).stdout


def sdk_for(target_dir, software, architecture):
    sdk_dir = f"cef_{software}_{architecture}"
    version = next(
        line.split('"')[1]
        for line in (ROOT / "third_party/cef/manifest.toml").read_text().splitlines()
        if line.startswith("version = ")
    )
    configured = os.environ.get("CEF_PATH")
    if configured:
        base = Path(configured)
        candidates = [base / version / sdk_dir, base]
    else:
        candidates = sorted(
            (target_dir / "release/build").glob(f"cef-dll-sys-*/out/{sdk_dir}"),
            key=lambda path: path.stat().st_mtime,
            reverse=True,
        )
    for candidate in candidates:
        manifest = candidate / "archive.json"
        if manifest.is_file() and json.loads(manifest.read_text())["name"].startswith(f"cef_binary_{version}+"):
            return candidate
    raise SystemExit(f"The CEF {version} SDK was not found for {software} {architecture}.")


def package_windows(target_dir, sdk):
    release = target_dir / "release"
    bootstrap = next((directory / "bootstrap.exe" for directory in (sdk / "Release", sdk)
        if (directory / "bootstrap.exe").is_file()), None)
    if bootstrap is None:
        raise SystemExit("This CEF distribution does not include the Windows sandbox bootstrap.")
    output = target_dir / "SID-windows"
    with tempfile.TemporaryDirectory(dir=target_dir) as temp:
        staging = Path(temp) / output.name
        staging.mkdir()
        shutil.copy2(bootstrap, staging / "SID.exe")
        shutil.copy2(release / "sid_app.dll", staging / "SID.dll")
        runtime_suffixes = {".pak", ".dll", ".bin", ".dat", ".json"}
        for item in release.iterdir():
            if item.is_file() and item.name != "sid_app.dll" and item.suffix in runtime_suffixes:
                shutil.copy2(item, staging / item.name)
        shutil.copytree(release / "locales", staging / "locales")
        for name in ("LICENSE.txt", "CREDITS.html"):
            if (sdk / name).is_file():
                shutil.copy2(sdk / name, staging / f"CEF-{name}")
        if output.exists():
            shutil.rmtree(output)
        staging.replace(output)
    return output / "SID.exe"


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cef-sdk", type=Path, help="Use a compatible local CEF SDK instead of Cargo's download")
    args = parser.parse_args()
    if args.cef_sdk:
        os.environ["CEF_PATH"] = str(args.cef_sdk.resolve())
    target_dir = Path(json.loads(cargo("metadata", "--no-deps", "--format-version", "1"))["target_directory"])
    architecture = {"arm64": "aarch64", "aarch64": "aarch64", "amd64": "x86_64", "x86_64": "x86_64"}[platform.machine().lower()]
    system = platform.system()
    if system == "Windows":
        subprocess.run(["cargo", "rustc", "--locked", "--release", "-p", "desktop", "--lib", "--crate-type", "cdylib"], cwd=ROOT, check=True)
        print(package_windows(target_dir, sdk_for(target_dir, "windows", architecture)))
        return
    if system not in ("Darwin", "Linux"):
        raise SystemExit(f"Unsupported desktop host {system}")
    subprocess.run(["cargo", "build", "--locked", "--release", "-p", "desktop", "--bin", "sid"], cwd=ROOT, check=True)
    binary = target_dir / "release/sid"
    if system == "Darwin":
        sdk = sdk_for(target_dir, "macos", architecture)
        subprocess.run([sys.executable, str(ROOT / "packaging/macos/bundle.py"), "--binary", str(binary),
            "--cef-sdk", str(sdk), "--output", str(target_dir / "SID.app")], check=True)
        subprocess.run(["codesign", "--verify", "--deep", str(target_dir / "SID.app")], check=True)
    else:
        print(binary)


if __name__ == "__main__":
    main()
