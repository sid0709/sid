#!/usr/bin/env python3
"""Build SID for the host desktop OS, package its Chromium runtime, and write release archives.

    python3 packaging/build.py                          build, package, checksum (CEF as Cargo downloads it)
    python3 packaging/build.py --cef-dist DIR_OR_URL    take the engine from a CEF distribution of your own

`--cef-dist` (or the environment variable SID_CEF_DIST) is how the codec-enabled CEF of packaging/cef-build goes into a
release: a folder is a CEF SDK (`cef_macos_aarch64`, or the folder around it: `<version>-codecs/`), and an address is the
base of a custom CEF index (what download-cef reads as CEF_DOWNLOAD_URL; the release of .github/workflows/cef-build.yml).
Cargo builds against that SDK and the same one is bundled, with its licence notices. See docs/cef-codecs.md.

On macOS the app is signed and notarized when the environment says so (SID_SIGN_IDENTITY, SID_NOTARY_*; see
packaging/macos/signing.py) and signed ad hoc otherwise, and a disk image laid out for dragging Sid onto Applications
is made as well as the zip.
On Windows the MSVC developer environment is loaded when the shell has none (packaging/windows/msvc_env.py).
Every archive carries LICENSE and THIRD_PARTY.md (packaging/notices.py). docs/release.md has the whole procedure.
"""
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
# Files beside the archives that are not themselves part of the release's checksum list.
UNLISTED_SUFFIXES = {".asc", ".sig"}
UNLISTED_NAMES = {"SHA256SUMS", "SHA256SUMS.sig", "SHA256SUMS.asc"}

sys.path.insert(0, str(ROOT / "packaging"))
sys.path.insert(0, str(ROOT / "packaging/macos"))

import sign_in_settings  # noqa: E402 (needs the paths above)


def cargo(*args):
    return subprocess.run(["cargo", *args], cwd=ROOT, check=True, stdout=subprocess.PIPE, text=True).stdout


def manifest_version():
    return next(
        line.split('"')[1]
        for line in (ROOT / "third_party/cef/manifest.toml").read_text().splitlines()
        if line.startswith("version = ")
    )


def sdk_candidates(base, version, sdk_dir):
    """Where an SDK may be below a folder somebody named: the SDK itself, the folder `download-cef` makes in it, the
    versioned layout of CEF_PATH, or the folder packaging/cef-build installs (`<version>-codecs/`)."""
    base = Path(base)
    return [base, base / sdk_dir, base / version / sdk_dir, base / f"{version}-codecs" / sdk_dir]


def is_sdk(candidate, version):
    manifest = candidate / "archive.json"
    if not manifest.is_file():
        return False
    try:
        return json.loads(manifest.read_text())["name"].startswith(f"cef_binary_{version}+")
    except (ValueError, KeyError):
        return False


def find_sdk(base, version, sdk_dir):
    """The CEF SDK for `version` below `base` (see sdk_candidates), or None."""
    return next((candidate for candidate in sdk_candidates(base, version, sdk_dir) if is_sdk(candidate, version)), None)


def sdk_for(target_dir, software, architecture):
    sdk_dir = f"cef_{software}_{architecture}"
    version = manifest_version()
    configured = os.environ.get("CEF_PATH")
    if configured:
        found = find_sdk(configured, version, sdk_dir)
        if found:
            return found
    else:
        build_dir = target_dir / "release/build"
        # Cargo names a build script's folder `<package>-<hash>`; newer releases use `<package>/<hash>`.
        candidates = sorted(
            [*build_dir.glob(f"cef-dll-sys-*/out/{sdk_dir}"), *build_dir.glob(f"cef-dll-sys/*/out/{sdk_dir}")],
            key=lambda path: path.stat().st_mtime,
            reverse=True,
        )
        for candidate in candidates:
            if is_sdk(candidate, version):
                return candidate
    raise SystemExit(f"The CEF {version} SDK was not found for {software} {architecture}.")


def configure_cef_dist(value, software, architecture):
    """Points Cargo at a CEF distribution of our own: a folder becomes CEF_PATH (the SDK found in it), an address becomes
    CEF_DOWNLOAD_URL (and CEF_PATH is dropped, so that cef-dll-sys downloads from it). Returns a sentence for the log."""
    sdk_dir = f"cef_{software}_{architecture}"
    version = manifest_version()
    if value.startswith(("http://", "https://")):
        os.environ["CEF_DOWNLOAD_URL"] = value.rstrip("/")
        os.environ.pop("CEF_PATH", None)
        return f"CEF is downloaded from {value.rstrip('/')} (its index.json lists the build)"
    found = find_sdk(Path(value).expanduser(), version, sdk_dir)
    if found is None:
        tried = ", ".join(str(path) for path in sdk_candidates(Path(value).expanduser(), version, sdk_dir))
        raise SystemExit(f"No CEF {version} SDK for {software} {architecture} in {value} (looked in {tried}).")
    os.environ["CEF_PATH"] = str(found)
    os.environ.pop("CEF_DOWNLOAD_URL", None)
    return f"CEF is {found}"


def load_msvc(architecture):
    sys.path.insert(0, str(ROOT / "packaging" / "windows"))
    import msvc_env

    note = msvc_env.load(architecture)
    if note:
        print(note)


def add_notices(destination, sdk, layout):
    import notices

    return notices.write_notices(Path(destination), sdk, layout)


def brand_windows(folder, version):
    """Sid's icon and version on SID.exe, which is CEF's bootstrap and would show CEF's (packaging/windows/brand_exe.py,
    which also signs it and SID.dll for a release)."""
    sys.path.insert(0, str(ROOT / "packaging" / "windows"))
    import brand_exe

    brand_exe.brand(folder, version)


def runtime_dir(release):
    """Where cef-dll-sys put Chromium's runtime files. It copies them three folders above its OUT_DIR, which is
    `release/` with Cargo's older build layout and `release/build/` with the newer one."""
    newer = release / "build"
    return newer if (newer / "locales").is_dir() else release


def add_vc_runtime(staging):
    """vcruntime140.dll beside SID.dll: Windows does not come with it (packaging/windows/msvc_env.py)."""
    sys.path.insert(0, str(ROOT / "packaging" / "windows"))
    import msvc_env

    architecture = "aarch64" if platform.machine().lower() in ("arm64", "aarch64") else "x86_64"
    for library in msvc_env.runtime_dlls(architecture):
        shutil.copy2(library, staging / library.name)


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
        shutil.copy2(ROOT / "packaging/crash_reporter.cfg", staging / "crash_reporter.cfg")
        shutil.copy2(release / "sid_app.dll", staging / "SID.dll")
        runtime = runtime_dir(release)
        for item in runtime.iterdir():
            if item.is_file() and item.name != "sid_app.dll" and item.suffix in WINDOWS_RUNTIME_SUFFIXES:
                shutil.copy2(item, staging / item.name)
        shutil.copytree(runtime / "locales", staging / "locales")
        add_vc_runtime(staging)
        brand_windows(staging, version)
        add_notices(staging, sdk, "flat")
        (staging / PACKAGE_MARKER).write_text(f"{version}\n")
        if output.exists():
            shutil.rmtree(output)
        staging.replace(output)
    return output


def is_linux_runtime(name):
    return name == "chrome-sandbox" or name.endswith(".so") or ".so." in name or Path(name).suffix in LINUX_RUNTIME_SUFFIXES


def package_linux(target_dir, sdk, version):
    release = target_dir / "release"
    runtime = runtime_dir(release)
    if not (runtime / "libcef.so").is_file():
        raise SystemExit("The CEF runtime for Linux is missing from target/release; build with the CEF SDK first.")
    output = target_dir / "SID-linux"
    with tempfile.TemporaryDirectory(dir=target_dir) as temp:
        staging = Path(temp) / output.name
        staging.mkdir()
        shutil.copy2(release / "sid", staging / "sid")
        shutil.copy2(ROOT / "packaging/crash_reporter.cfg", staging / "crash_reporter.cfg")
        for item in runtime.iterdir():
            if item.is_file() and item.name != "sid" and is_linux_runtime(item.name):
                shutil.copy2(item, staging / item.name)
        if (runtime / "locales").is_dir():
            shutil.copytree(runtime / "locales", staging / "locales")
        add_notices(staging, sdk, "flat")
        (staging / PACKAGE_MARKER).write_text(f"{version}\n")
        if output.exists():
            shutil.rmtree(output)
        staging.replace(output)
    return output


def archive_macos(bundle, archive):
    # ditto keeps the framework's symlinks and bundle metadata; zipfile would not.
    subprocess.run(["ditto", "-c", "-k", "--sequesterRsrc", "--keepParent", str(bundle), str(archive)], check=True)


def archive_dmg(bundle, archive, version="", notarized=False):
    """A disk image you open and drag onto Applications (packaging/macos/dmg.py). The image is the same for every
    build; `version` and `notarized` are still taken so that scripts written for the old image keep working."""
    import dmg

    dmg.build_dmg(bundle, archive)


def package_macos(target_dir, dist, version, artifact_arch, sdk):
    """The macOS release files: SID.app (signed as the environment says), its zip for the in-app updater, and the disk
    image, signed and notarized when there is a Developer ID. Returns (the app, the disk image)."""
    import signing

    settings = signing.settings_from_env()
    for warning in settings.warnings:
        print(f"warning: {warning}", file=sys.stderr)
    binary = target_dir / "release/sid"
    bundle = target_dir / "SID.app"
    subprocess.run([sys.executable, str(ROOT / "packaging/macos/bundle.py"), "--binary", str(binary),
        "--cef-sdk", str(sdk), "--output", str(bundle), "--version", version], check=True)
    archive_macos(bundle, dist / f"SID-macos-{artifact_arch}.zip")
    image = dist / f"SID-macos-{artifact_arch}.dmg"
    archive_dmg(bundle, image)
    try:
        if settings.signed:
            signing.sign_disk_image(image, settings)
            signing.default_run(["codesign", "--verify", "--verbose=2", str(image)])
        if settings.notarized:
            signing.notarize(image, settings)
            signing.staple(image)
            signing.default_run(signing.gatekeeper_command(image, "open"))
            print(f"{image.name}: accepted by Gatekeeper, notarization ticket stapled")
    except signing.SigningError as error:
        raise SystemExit(f"The disk image: {error}")
    print(f"macOS release: {settings.mode()}")
    return bundle, image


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


def is_listed(path):
    """Whether a file of the release folder is one of the release's files (and so has a line in SHA256SUMS): not the
    checksum list itself, not a signature of anything."""
    return path.is_file() and path.name not in UNLISTED_NAMES and path.suffix not in UNLISTED_SUFFIXES


def write_checksums(folder):
    lines = [f"{sha256(archive)}  {archive.name}"
        for archive in sorted(folder.iterdir())
        if is_listed(archive)]
    (folder / "SHA256SUMS").write_text("\n".join(lines) + "\n")
    # A signature (packaging/sign_release.py, packaging/sign.py) made for the old checksums does not fit these.
    (folder / "SHA256SUMS.sig").unlink(missing_ok=True)
    (folder / "SHA256SUMS.asc").unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--cef-sdk", type=Path, help="Use a compatible local CEF SDK instead of Cargo's download")
    parser.add_argument("--cef-dist", help="A CEF distribution of your own: a folder (the SDK or the one around it) or the "
        "address of a custom CEF index. Default: $SID_CEF_DIST, else $CEF_PATH, else CEF's own download")
    args = parser.parse_args()
    metadata = json.loads(cargo("metadata", "--no-deps", "--format-version", "1"))
    target_dir = Path(metadata["target_directory"])
    version = next(package["version"] for package in metadata["packages"] if package["name"] == "desktop")
    architecture = {"arm64": "aarch64", "aarch64": "aarch64", "amd64": "x86_64", "x86_64": "x86_64"}[platform.machine().lower()]
    artifact_arch = {"aarch64": "arm64", "x86_64": "x86_64"}[architecture]
    system = platform.system()
    software = {"Windows": "windows", "Darwin": "macos", "Linux": "linux"}.get(system)
    if software is None:
        raise SystemExit(f"Unsupported desktop host {system}")
    if args.cef_sdk:
        os.environ["CEF_PATH"] = str(args.cef_sdk.resolve())
    else:
        dist_value = args.cef_dist or os.environ.get("SID_CEF_DIST", "").strip()
        if dist_value:
            print(configure_cef_dist(dist_value, software, architecture))
    # The account server and the sign-in clients are compiled in: a bundle without them shows only the email sign-in.
    added, notes = sign_in_settings.fill(os.environ)
    os.environ.update(added)
    for note in notes:
        print(note)
    dist = target_dir / "dist" / version
    dist.mkdir(parents=True, exist_ok=True)
    if system == "Windows":
        load_msvc(architecture)
        subprocess.run(["cargo", "rustc", "--locked", "--release", "-p", "desktop", "--lib", "--crate-type", "cdylib"], cwd=ROOT, check=True)
        folder = package_windows(target_dir, sdk_for(target_dir, "windows", architecture), version)
        archive_zip(folder, dist / f"SID-windows-{artifact_arch}.zip")
        print(folder / "SID.exe")
    elif system == "Darwin":
        subprocess.run(["cargo", "build", "--locked", "--release", "-p", "desktop", "--bin", "sid"], cwd=ROOT, check=True)
        bundle, image = package_macos(target_dir, dist, version, artifact_arch, sdk_for(target_dir, "macos", architecture))
        print(bundle)
        print(image)
    else:
        subprocess.run(["cargo", "build", "--locked", "--release", "-p", "desktop", "--bin", "sid"], cwd=ROOT, check=True)
        folder = package_linux(target_dir, sdk_for(target_dir, "linux", architecture), version)
        archive_tar_gz(folder, dist / f"SID-linux-{artifact_arch}.tar.gz")
        print(folder / "sid")
    write_checksums(dist)
    print(dist / "SHA256SUMS")


if __name__ == "__main__":
    main()
