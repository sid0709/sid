#!/usr/bin/env python3
"""Bundle the SID executable with the CEF SDK selected by Cargo.

What the bundle is signed with comes from the environment (packaging/macos/signing.py): with nothing set it is
signed ad hoc, as a build on this Mac always was; with SID_SIGN_IDENTITY (a Developer ID Application certificate in the
keychain) it is signed inside out with the hardened runtime, a secure timestamp and the entitlements Chromium's helpers
need; with a notarization credential as well (SID_NOTARY_PROFILE, an API key or an Apple ID) it is then sent to Apple's
notary service, the ticket is stapled to it, and Gatekeeper's verdict is checked. The licence notices of Sid and of the
engine go into Contents/Resources (packaging/notices.py).

Tor is built into the app (Contents/Resources/tor) for Sid's Tor windows: the newest stable Tor Expert Bundle, fetched
and checked by Sid itself (`sid --install-tor`, the same download and check as Settings > Tor Window: the Tor Project's
list of hashes, signed by its pinned key). A failed download is tried again (a dropped connection is common); if it still
fails the app is built without Tor, and Settings > Tor Window offers the download. SID_BUNDLE_TOR=0 leaves it out on
purpose, and SID_REQUIRE_TOR=1 (what packaging/release.py sets) turns a build without it into an error, so a release
never goes out without it by accident.
"""
import argparse
import os
import plistlib
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import entitlements  # noqa: E402,F401
import notices  # noqa: E402
import signing  # noqa: E402
import voice_privacy  # noqa: E402


FRAMEWORK = "Chromium Embedded Framework.framework"
TOR_ATTEMPTS = 3
TOR_RETRY_SECONDS = 5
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
        voice_privacy.install(bundle, info)
        info["CFBundleURLTypes"] = [{
            "CFBundleURLName": identifier,
            "CFBundleTypeRole": "Viewer",
            "LSHandlerRank": "Alternate",
            "CFBundleURLSchemes": ["http", "https"],
        }]
    else:
        info["LSUIElement"] = True  # CEF helpers run without a Dock icon.
    with (bundle / "Contents/Info.plist").open("wb") as output:
        plistlib.dump(info, output)


def install_icon(bundle):
    """Install the light Sid icon as the bundle icon. Dark mode is applied at runtime."""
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


def install_tor(bundle, binary):
    """Builds the official Tor into the app, in Contents/Resources/tor, where Sid looks for it first. It is signed with
    the rest of the app. Its pluggable transports are left out: Sid's Tor uses no bridges. Says whether it is in. A
    failed download is tried again; with SID_REQUIRE_TOR=1 a build that still has no Tor stops instead of warning."""
    if os.environ.get("SID_BUNDLE_TOR", "1") == "0":
        print("Tor: not built in (SID_BUNDLE_TOR=0)")
        return False
    folder = bundle / "Contents/Resources/tor"
    version = ""
    for attempt in range(1, TOR_ATTEMPTS + 1):
        result = subprocess.run([str(binary), "--install-tor", str(folder)], stdout=subprocess.PIPE,
                                universal_newlines=True)
        version = result.stdout.strip() if result.returncode == 0 else ""
        if version:
            break
        shutil.rmtree(folder, ignore_errors=True)
        if attempt < TOR_ATTEMPTS:
            print(f"Tor: the download failed, trying again ({attempt}/{TOR_ATTEMPTS})", file=sys.stderr)
            time.sleep(TOR_RETRY_SECONDS)
    if not version:
        if os.environ.get("SID_REQUIRE_TOR") == "1":
            raise SystemExit("Tor was not built into the app, and SID_REQUIRE_TOR=1 says a release must hold it. "
                             "Check the network and run the build again.")
        print("warning: Tor was not built into the app; Settings > Tor Window offers the download",
              file=sys.stderr)
        return False
    for transports in folder.glob("*/tor/pluggable_transports"):
        shutil.rmtree(transports)
    print(f"Tor {version}: built into the app")
    return True


def notarize_app(app, settings):
    """Sends the signed app to Apple's notary service (as a zip, which is what the service takes for an app), staples the
    ticket to the app, and checks Gatekeeper accepts it."""
    with tempfile.TemporaryDirectory() as folder:
        archive = Path(folder) / f"{app.stem}.zip"
        subprocess.run(["ditto", "-c", "-k", "--keepParent", str(app), str(archive)], check=True)
        signing.notarize(archive, settings)
    signing.staple(app)
    signing.verify_app(app, settings)


def build_bundle(binary, sdk, output, version, settings=None):
    settings = settings or signing.settings_from_env()
    for warning in settings.warnings:
        print(f"warning: {warning}", file=sys.stderr)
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

    for suffix, identifier_suffix in (
        ("", ""), (" (GPU)", ".gpu"), (" (Renderer)", ".renderer"),
        (" (Plugin)", ".plugin"), (" (Alerts)", ".alerts"),
    ):
        name = f"SID Helper{suffix}"
        helper = frameworks / f"{name}.app"
        executable(helper, name, binary)
        plist(helper, name, f"org.sid.browser.helper{identifier_suffix}", version)

    notices.write_notices(staging / "Contents/Resources", sdk, "bundle")
    shutil.copy2(ROOT / "packaging/crash_reporter.cfg", staging / "Contents/Resources/crash_reporter.cfg")
    install_tor(staging, binary)
    try:
        signing.sign_app(staging, settings)
    except signing.SigningError as error:
        raise SystemExit(f"Signing failed: {error}")
    if output.exists():
        shutil.rmtree(output)
    os.rename(staging, output)
    try:
        if settings.notarized:
            # Gatekeeper accepts the app only once Apple has notarized it, so before that only the seal is checked;
            # notarize_app runs the full check after stapling.
            for command in signing.verify_commands(output):
                signing.default_run(command)
            notarize_app(output, settings)
        else:
            signing.verify_app(output, settings)
    except signing.SigningError as error:
        raise SystemExit(str(error))
    print(f"{output.name}: {settings.mode()}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--cef-sdk", type=Path, required=True)
    parser.add_argument("--output", type=Path, default=Path("target/SID.app"))
    parser.add_argument("--version", default=workspace_version(), help="Bundle version, matching the release tag")
    args = parser.parse_args()
    build_bundle(args.binary, args.cef_sdk, args.output, args.version)
    print(args.output.resolve())
