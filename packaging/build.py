#!/usr/bin/env python3
"""Build SID for the host desktop OS, package its Chromium runtime, and write release archives."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess
import sys
import tarfile
import tempfile
import zipfile


ROOT = Path(__file__).resolve().parents[1]
FRAMEWORK = "Chromium Embedded Framework.framework"
# Written into each Windows and Linux package. The in-app updater replaces only folders that carry it.
PACKAGE_MARKER = ".sid-package"
WINDOWS_RUNTIME_SUFFIXES = {".pak", ".dll", ".bin", ".dat", ".json"}
LINUX_RUNTIME_SUFFIXES = {".pak", ".bin", ".dat", ".json"}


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


def package_windows(target_dir, sdk, version):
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
        for item in release.iterdir():
            if item.is_file() and item.name != "sid_app.dll" and item.suffix in WINDOWS_RUNTIME_SUFFIXES:
                shutil.copy2(item, staging / item.name)
        shutil.copytree(release / "locales", staging / "locales")
        for name in ("LICENSE.txt", "CREDITS.html"):
            if (sdk / name).is_file():
                shutil.copy2(sdk / name, staging / f"CEF-{name}")
        (staging / PACKAGE_MARKER).write_text(f"{version}\n")
        if output.exists():
            shutil.rmtree(output)
        staging.replace(output)
    return output


def is_linux_runtime(name):
    return name == "chrome-sandbox" or name.endswith(".so") or ".so." in name or Path(name).suffix in LINUX_RUNTIME_SUFFIXES


def package_linux(target_dir, sdk, version):
    release = target_dir / "release"
    if not (release / "libcef.so").is_file():
        raise SystemExit("The CEF runtime for Linux is missing from target/release; build with the CEF SDK first.")
    output = target_dir / "SID-linux"
    with tempfile.TemporaryDirectory(dir=target_dir) as temp:
        staging = Path(temp) / output.name
        staging.mkdir()
        shutil.copy2(release / "sid", staging / "sid")
        for item in release.iterdir():
            if item.is_file() and item.name != "sid" and is_linux_runtime(item.name):
                shutil.copy2(item, staging / item.name)
        if (release / "locales").is_dir():
            shutil.copytree(release / "locales", staging / "locales")
        for name in ("LICENSE.txt", "CREDITS.html"):
            if (sdk / name).is_file():
                shutil.copy2(sdk / name, staging / f"CEF-{name}")
        (staging / PACKAGE_MARKER).write_text(f"{version}\n")
        if output.exists():
            shutil.rmtree(output)
        staging.replace(output)
    return output


def archive_macos(bundle, archive):
    # ditto keeps the framework's symlinks and bundle metadata; zipfile would not.
    subprocess.run(["ditto", "-c", "-k", "--sequesterRsrc", "--keepParent", str(bundle), str(archive)], check=True)


def archive_dmg(bundle, archive):
    # A disk image you open and drag onto Applications. The link is created only after
    # the image is mounted: hdiutil -srcfolder would follow it and copy /Applications.
    usage = subprocess.run(["du", "-sk", str(bundle)], check=True, stdout=subprocess.PIPE, text=True)
    kilobytes = int(usage.stdout.split()[0])
    megabytes = kilobytes // 1024 + kilobytes // 10240 + 64
    with tempfile.TemporaryDirectory() as temp:
        folder = Path(temp)
        writable = folder / "writable.dmg"
        mount = folder / "mount"
        mount.mkdir()
        subprocess.run(["hdiutil", "create", "-size", f"{megabytes}m", "-fs", "HFS+",
            "-volname", "Sid", str(writable)], check=True)
        subprocess.run(["hdiutil", "attach", str(writable), "-nobrowse", "-noautoopen",
            "-mountpoint", str(mount)], check=True)
        try:
            subprocess.run(["ditto", str(bundle), str(mount / bundle.name)], check=True)
            (mount / "Applications").symlink_to("/Applications")
        finally:
            subprocess.run(["sync"], check=False)
            detached = subprocess.run(["hdiutil", "detach", str(mount)])
            if detached.returncode != 0:
                subprocess.run(["hdiutil", "detach", "-force", str(mount)], check=True)
        archive.unlink(missing_ok=True)
        subprocess.run(["hdiutil", "convert", str(writable), "-format", "UDZO", "-o", str(archive)], check=True)
    subprocess.run(["hdiutil", "verify", str(archive)], check=True)


def archive_zip(folder, archive):
    with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as zipped:
        for path in sorted(folder.rglob("*")):
            zipped.write(path, path.relative_to(folder.parent))


def archive_tar_gz(folder, archive):
    with tarfile.open(archive, "w:gz") as tar:
        tar.add(folder, arcname=folder.name)


def sha256(path):
    digest = hashlib.sha256()
    with path.open("rb") as file:
        for chunk in iter(lambda: file.read(1 << 20), b""):
            digest.update(chunk)
    return digest.hexdigest()


def write_checksums(folder):
    lines = [f"{sha256(archive)}  {archive.name}"
        for archive in sorted(folder.iterdir())
        if archive.is_file() and archive.name not in ("SHA256SUMS", "SHA256SUMS.sig")]
    (folder / "SHA256SUMS").write_text("\n".join(lines) + "\n")
    # A signature (packaging/sign_release.py) made for the old checksums does not fit these.
    (folder / "SHA256SUMS.sig").unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cef-sdk", type=Path, help="Use a compatible local CEF SDK instead of Cargo's download")
    args = parser.parse_args()
    if args.cef_sdk:
        os.environ["CEF_PATH"] = str(args.cef_sdk.resolve())
    metadata = json.loads(cargo("metadata", "--no-deps", "--format-version", "1"))
    target_dir = Path(metadata["target_directory"])
    version = next(package["version"] for package in metadata["packages"] if package["name"] == "desktop")
    architecture = {"arm64": "aarch64", "aarch64": "aarch64", "amd64": "x86_64", "x86_64": "x86_64"}[platform.machine().lower()]
    artifact_arch = {"aarch64": "arm64", "x86_64": "x86_64"}[architecture]
    dist = target_dir / "dist" / version
    dist.mkdir(parents=True, exist_ok=True)
    system = platform.system()
    if system == "Windows":
        subprocess.run(["cargo", "rustc", "--locked", "--release", "-p", "desktop", "--lib", "--crate-type", "cdylib"], cwd=ROOT, check=True)
        folder = package_windows(target_dir, sdk_for(target_dir, "windows", architecture), version)
        archive_zip(folder, dist / f"SID-windows-{artifact_arch}.zip")
        print(folder / "SID.exe")
    elif system == "Darwin":
        subprocess.run(["cargo", "build", "--locked", "--release", "-p", "desktop", "--bin", "sid"], cwd=ROOT, check=True)
        binary = target_dir / "release/sid"
        sdk = sdk_for(target_dir, "macos", architecture)
        bundle = target_dir / "SID.app"
        subprocess.run([sys.executable, str(ROOT / "packaging/macos/bundle.py"), "--binary", str(binary),
            "--cef-sdk", str(sdk), "--output", str(bundle), "--version", version], check=True)
        subprocess.run(["codesign", "--verify", "--deep", str(bundle)], check=True)
        archive_macos(bundle, dist / f"SID-macos-{artifact_arch}.zip")
        archive_dmg(bundle, dist / f"SID-macos-{artifact_arch}.dmg")
        print(bundle)
        print(dist / f"SID-macos-{artifact_arch}.dmg")
    elif system == "Linux":
        subprocess.run(["cargo", "build", "--locked", "--release", "-p", "desktop", "--bin", "sid"], cwd=ROOT, check=True)
        folder = package_linux(target_dir, sdk_for(target_dir, "linux", architecture), version)
        archive_tar_gz(folder, dist / f"SID-linux-{artifact_arch}.tar.gz")
        print(folder / "sid")
    else:
        raise SystemExit(f"Unsupported desktop host {system}")
    write_checksums(dist)
    print(dist / "SHA256SUMS")


if __name__ == "__main__":
    main()
