#!/usr/bin/env python3
"""Bundle the SID executable with the CEF SDK selected by Cargo."""
import argparse
import os
import plistlib
import re
import shutil
import struct
import subprocess
from pathlib import Path


FRAMEWORK = "Chromium Embedded Framework.framework"
ROOT = Path(__file__).resolve().parents[2]
# ICNS PNG resource types for standard and Retina icon sizes.
ICON_RESOURCES = (
    (b"icp4", 16), (b"icp5", 32), (b"icp6", 64), (b"ic07", 128),
    (b"ic08", 256), (b"ic09", 512), (b"ic10", 1024), (b"ic11", 32),
    (b"ic12", 64), (b"ic13", 256), (b"ic14", 512),
)


def workspace_version():
    text = (ROOT / "Cargo.toml").read_text()
    return re.search(r'^version = "([^"]+)"', text, re.MULTILINE).group(1)


def plist(bundle, name, identifier, version):
    info = {
        "CFBundleExecutable": name,
        "CFBundleIdentifier": identifier,
        "CFBundleName": name,
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": version,
        "LSMinimumSystemVersion": "13.0",
        "NSHighResolutionCapable": True,
    }
    if name == "SID":
        info["CFBundleIconFile"] = "AppIcon"
        info["CFBundleDisplayName"] = "Sid"
        info["NSCameraUsageDescription"] = "Sid uses the camera when you allow a website to access it."
        info["NSMicrophoneUsageDescription"] = "Sid uses the microphone when you allow a website to access it."
        info["CFBundleURLTypes"] = [{
            "CFBundleURLName": identifier,
            "CFBundleTypeRole": "Viewer",
            "LSHandlerRank": "Alternate",
            "CFBundleURLSchemes": ["http", "https"],
        }]
    with (bundle / "Contents/Info.plist").open("wb") as output:
        plistlib.dump(info, output)


def install_icon(bundle):
    """Install the S-loop tiles as the bundle icon. Dark mode is applied at runtime."""
    source_dir = ROOT / "assets/icon"
    resources = []
    for kind, pixels in ICON_RESOURCES:
        source = source_dir / f"AppIcon-{pixels}.png"
        if not source.is_file():
            raise SystemExit(f"Sid app icon is missing: {source}")
        png = source.read_bytes()
        resources.append(struct.pack(">4sI", kind, len(png) + 8) + png)
    icons = b"".join(resources)
    destination = bundle / "Contents/Resources/AppIcon.icns"
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_bytes(struct.pack(">4sI", b"icns", len(icons) + 8) + icons)


def executable(bundle, name, binary):
    destination = bundle / "Contents/MacOS" / name
    destination.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(binary, destination)


def sign(bundle):
    subprocess.run(["codesign", "--force", "--sign", "-", str(bundle)], check=True)


def build_bundle(binary, sdk, output, version):
    framework = next((candidate for candidate in (
        sdk / "Release" / FRAMEWORK, sdk / FRAMEWORK,
    ) if candidate.is_dir()), None)
    if framework is None:
        raise SystemExit(f"CEF framework is missing from {sdk}")

    output.parent.mkdir(parents=True, exist_ok=True)
    staging = output.parent / f"{output.stem}.building.app"
    if staging.exists():
        shutil.rmtree(staging)
    executable(staging, "SID", binary)
    plist(staging, "SID", "org.sid.browser", version)
    install_icon(staging)
    frameworks = staging / "Contents/Frameworks"
    frameworks.mkdir()
    shutil.copytree(framework, frameworks / FRAMEWORK, symlinks=True)
    sign(frameworks / FRAMEWORK)

    for suffix, identifier_suffix in (
        ("", ""), (" (GPU)", ".gpu"), (" (Renderer)", ".renderer"),
        (" (Plugin)", ".plugin"), (" (Alerts)", ".alerts"),
    ):
        name = f"SID Helper{suffix}"
        helper = frameworks / f"{name}.app"
        executable(helper, name, binary)
        plist(helper, name, f"org.sid.browser.helper{identifier_suffix}", version)
        sign(helper)

    licenses = staging / "Contents/Resources/CEF"
    licenses.mkdir(parents=True)
    for name in ("LICENSE.txt", "CREDITS.html"):
        if (sdk / name).is_file():
            shutil.copy2(sdk / name, licenses / name)
    sign(staging)
    if output.exists():
        shutil.rmtree(output)
    os.rename(staging, output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--cef-sdk", type=Path, required=True)
    parser.add_argument("--output", type=Path, default=Path("target/SID.app"))
    parser.add_argument("--version", default=workspace_version(), help="Bundle version, matching the release tag")
    args = parser.parse_args()
    build_bundle(args.binary, args.cef_sdk, args.output, args.version)
    print(args.output.resolve())
