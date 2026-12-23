#!/usr/bin/env python3
"""Makes the Windows files of a release on a Windows PC, for packaging/release-mac.sh --windows to sign and publish.

    python packaging/release_windows.py check     what a release build needs is there
    python packaging/release_windows.py build     check, then build the zip and the MSI and verify them
    python packaging/release_windows.py verify    check the files of the last build again

The build is of this checkout's commit, which must be the one the Mac releases: clean, and level with origin/main. It
leaves target/dist/<version> with the zip the app updates from, the MSI, their SHA256SUMS and windows-release.json
(version, commit, update key). Copy that folder to the Mac. The private key is never needed here: the Mac joins these
checksum lines into its own list and signs that.

Settings come from the environment, and from ~/actions-runner-sid/.env for each SID_* name it leaves out, as for
release.py:

    SID_UPDATE_PUBLIC_KEY   the public half of the release key, 44 characters (`release_join.py public-key` on the Mac
                            prints it): a build without it never installs an update
    SID_CEF_DIST            Sid's codec-enabled CEF with its engine patches (docs/cef-codecs.md); else $CEF_PATH
    SID_SIGNIN_GOOGLE_CLIENT_ID and _SECRET, or ../sid-server/secrets/client_secret_desktop.json
    SID_SIGNIN_MICROSOFT_CLIENT_ID, SID_SERVER_URL, SID_CRASH_URL and SID_CRASH_KEY: optional, as for the Mac

docs/release.md, "The Windows files", has the steps and what to install on the PC.
"""
from __future__ import annotations

import argparse
import base64
import binascii
import json
import os
import platform
import re
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "packaging"))
sys.path.insert(0, str(ROOT / "packaging/windows"))

import build_msi  # noqa: E402
import harness_pin  # noqa: E402
import release  # noqa: E402
import release_files  # noqa: E402
import sidwin_common  # noqa: E402
import sign_in_settings  # noqa: E402
from release_versions import ReleaseError, notice_problems, version_problems, workspace_version  # noqa: E402

say = release.say


def public_key(environ):
    """The public half of the release key the app is built with, or an error that says how to get it."""
    value = environ.get("SID_UPDATE_PUBLIC_KEY", "").strip()
    try:
        usable = len(value) == 44 and len(base64.b64decode(value, validate=True)) == 32
    except (binascii.Error, ValueError):
        usable = False
    if not usable:
        raise ReleaseError("set SID_UPDATE_PUBLIC_KEY to the 44 characters `python3 packaging/release_join.py "
                           "public-key` prints on the Mac: without it the Windows app never installs an update")
    return value


def cef_dist(environ):
    """Where the engine comes from: SID_CEF_DIST, else the CEF_PATH a developer build here already uses."""
    return environ.get("SID_CEF_DIST", "").strip() or environ.get("CEF_PATH", "").strip()


def settings(environ):
    """What a Windows build takes from the environment, as release.py's Config: the Mac's own fields stay empty."""
    def get(name):
        return environ.get(name, "").strip()

    return release.Config(
        identity="", notary_profile="", cef_dist=cef_dist(environ), key=Path(), server_url=get("SID_SERVER_URL"),
        signin_id=get("SID_SIGNIN_GOOGLE_CLIENT_ID"), signin_secret=get("SID_SIGNIN_GOOGLE_CLIENT_SECRET"),
        microsoft_id=get("SID_SIGNIN_MICROSOFT_CLIENT_ID"), crash_url=get("SID_CRASH_URL"),
        crash_key=get("SID_CRASH_KEY"))


def git(*arguments):
    return release.run(["git", *arguments]).stdout.strip()


def checkout_problems():
    """The Mac releases origin/main, so the Windows files must be of that very commit, with nothing changed."""
    problems = []
    changes = git("status", "--porcelain")
    if changes:
        problems.append("these files differ from the commit: " + ", ".join(line[2:].strip() for line in changes.splitlines()))
    if release.run(["git", "fetch", "--quiet", "origin", "main"], check=False).returncode != 0:
        problems.append("git fetch origin main failed")
    elif git("rev-parse", "HEAD") != git("rev-parse", "origin/main"):
        problems.append("this checkout is not at origin/main: git switch main, then git pull")
    return problems


def problems(environ):
    """Everything that would make the build unfit for a release, one line each."""
    found = []
    if platform.system() != "Windows":
        found.append("this makes the Windows files of a release: run it on a Windows PC")
    found += harness_pin.problems(ROOT)
    found += version_problems() + notice_problems()
    found += checkout_problems()
    try:
        public_key(environ)
    except ReleaseError as error:
        found.append(str(error))
    cef = cef_dist(environ)
    if not cef:
        found.append("set SID_CEF_DIST to Sid's codec CEF (docs/cef-codecs.md): CEF's own has none of Sid's engine patches")
    elif not re.match(r"https?://", cef) and not Path(cef).expanduser().is_dir():
        found.append(f"SID_CEF_DIST is not a folder: {cef}")
    config = settings(environ)
    found += release.client_problems(config) + release.crash_problems(config)
    if not shutil.which("cargo"):
        found.append("cargo is not on PATH: install Rust")
    if not shutil.which("wix"):
        found.append("wix is not on PATH, and the installer needs it. " + build_msi.install_hint())
    return found


def check(environ):
    found = problems(environ)
    if found:
        raise ReleaseError("Not ready:\n- " + "\n- ".join(found))
    say(f"ready to build the Windows files of Sid {workspace_version()} at {git('rev-parse', 'HEAD')[:9]}")


def architecture():
    """x86_64 or arm64, as packaging/build.py names this machine's archives."""
    return sidwin_common.ARTIFACT_ARCH[sidwin_common.wix_arch(platform.machine())]


def build(environ):
    """The zip and the MSI in target/dist/<version>, verified, with the record the Mac checks. Returns that folder."""
    check(environ)
    version, head, key = workspace_version(), git("rev-parse", "HEAD"), public_key(environ)
    dist = release.dist_dir(version)
    shutil.rmtree(dist, ignore_errors=True)  # no stale file may end up in the checksums
    env = release.build_env(settings(environ), key)
    say(f"Building Sid {version} for Windows: compile, package, the MSI (this takes a long time)")
    release.run([sys.executable, ROOT / "packaging/build.py"], env=env, capture=False)
    release.run([sys.executable, ROOT / "packaging/windows/build_msi.py", "--version", version,
                 "--source", dist.parent.parent / "SID-windows", "--output-dir", dist], env=env, capture=False)
    record = dist / release_files.WINDOWS_RECORD
    record.write_text(json.dumps({"version": version, "commit": head, "arch": architecture(), "public_key": key},
                                 indent=2) + "\n", encoding="utf-8")
    failed = release_files.windows_problems(dist, version, head, key)
    if git("rev-parse", "HEAD") != head or git("status", "--porcelain"):
        failed.append("the checkout changed while it was being built")
    if failed:
        record.unlink()  # without it the Mac does not take these files
        raise ReleaseError("The build cannot be released:\n- " + "\n- ".join(failed))
    say(f"\nThe Windows files of Sid {version}, from {head[:9]}: {dist}")
    say("Copy that folder to the Mac, then run there: packaging/release-mac.sh --windows <the copy>")
    return dist


def verify(environ):
    version = workspace_version()
    dist = release.dist_dir(version)
    key = environ.get("SID_UPDATE_PUBLIC_KEY", "").strip() or None
    failed = release_files.windows_problems(dist, version, git("rev-parse", "HEAD"), key)
    if failed:
        raise ReleaseError(f"{dist} cannot be released:\n- " + "\n- ".join(failed))
    say(f"ok: {dist} holds the Windows files of Sid {version}")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["check", "build", "verify"])
    command = parser.parse_args(argv).command
    filled = release.settings_from_runner()
    if filled:
        say(f"settings from {sign_in_settings.RUNNER_ENV} and the sign-in client JSON: {', '.join(filled)}")
    try:
        {"check": check, "build": build, "verify": verify}[command](os.environ)
    except ReleaseError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
