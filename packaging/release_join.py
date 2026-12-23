#!/usr/bin/env python3
"""Adds the Windows files of a release to the Mac's, so that one signed SHA256SUMS covers both.
packaging/release-mac.sh --windows runs it.

    python3 packaging/release_join.py check FOLDER --version V --commit HASH       may these files be in the release?
    python3 packaging/release_join.py take FOLDER KEEP --version V --commit HASH   check them, and keep a copy in KEEP
    python3 packaging/release_join.py join KEEP STAGE      add KEEP's files to the Mac's release in STAGE and sign it
    python3 packaging/release_join.py public-key           the update key to build the Windows app with

FOLDER is target/dist/<version> as `release_windows.py build` left it on the Windows PC. The private key is the one
release.py uses (SID_UPDATE_SIGNING_KEY_FILE, default ~/keys/sid-update-signing-key.pem): it never leaves the Mac.
"""
from __future__ import annotations

import argparse
import os
import shutil
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "packaging"))

import release  # noqa: E402
import sign_release  # noqa: E402
from release_files import (  # noqa: E402
    WINDOWS_RECORD,
    parse_checksums,
    sha256,
    windows_names,
    windows_problems,
    windows_record,
)
from release_versions import ReleaseError  # noqa: E402

say = release.say


def signing_key(environ):
    return Path(environ.get("SID_UPDATE_SIGNING_KEY_FILE", "").strip() or release.DEFAULT_KEY).expanduser()


def key_public_half(key):
    """The public key, base64, that goes with the private key file."""
    if not key.is_file():
        raise ReleaseError(f"no update signing key at {key}")
    return sign_release.public_key_b64(sign_release.find_openssl(), key)


def check(folder, version, commit, public):
    """Stops unless the Windows files in `folder` belong to this release: its version, its commit, the key that signs
    it, their digests and what the zip holds. Returns their record."""
    found = windows_problems(folder, version, commit, public)
    if found:
        raise ReleaseError(f"{folder}:\n- " + "\n- ".join(found))
    record = windows_record(folder)
    say(f"Windows files: {' and '.join(windows_names(record['arch']))}, built from {commit[:9]} for this update key")
    return record


def take(folder, keep, version, commit, public):
    """Checks the files and copies them into `keep`, where a release that is run again finds them."""
    record = check(folder, version, commit, public)
    folder, keep = Path(folder).resolve(), Path(keep).resolve()
    if folder == keep:
        return
    partial = keep.with_name(keep.name + ".partial")
    shutil.rmtree(partial, ignore_errors=True)
    partial.mkdir(parents=True)
    for name in (*windows_names(record["arch"]), "SHA256SUMS", WINDOWS_RECORD):
        shutil.copy2(folder / name, partial / name)
    shutil.rmtree(keep, ignore_errors=True)
    partial.rename(keep)


def join(keep, stage, key, public):
    """Puts the kept Windows files beside the Mac's in `stage`, writes one SHA256SUMS for all of them, sorted by name,
    and signs that: the Mac's own signature was for the shorter list."""
    keep, stage = Path(keep), Path(stage)
    record = windows_record(keep)
    if record is None:
        raise ReleaseError(f"{keep} holds no Windows files")
    checksums = stage / "SHA256SUMS"
    sums = parse_checksums(checksums.read_text())
    if any(name.startswith("SID-windows-") for name in sums):
        raise ReleaseError(f"{checksums} already lists Windows files")
    kept = parse_checksums((keep / "SHA256SUMS").read_text())
    for name in windows_names(record["arch"]):
        shutil.copy2(keep / name, stage / name)
        digest = sha256(stage / name)
        if digest != kept.get(name):
            raise ReleaseError(f"{name} is not the file that was checked")
        sums[name] = digest
    (stage / "SHA256SUMS.sig").unlink(missing_ok=True)
    # Bytes, not text: the signature is of exactly these, and the server's `shasum -c` wants plain line ends.
    checksums.write_bytes("".join(f"{sums[name]}  {name}\n" for name in sorted(sums)).encode())
    sign_release.sign(argparse.Namespace(dist=str(stage), key=str(key), public_key=public))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    for command, folders in (("check", ["folder"]), ("take", ["folder", "keep"]), ("join", ["keep", "stage"]),
                             ("public-key", [])):
        added = commands.add_parser(command)
        for name in folders:
            added.add_argument(name, type=Path)
        if command in ("check", "take"):
            added.add_argument("--version", required=True)
            added.add_argument("--commit", required=True)
    args = parser.parse_args(argv)
    release.settings_from_runner()  # where the signing key is, when the runner's settings name it
    try:
        key = signing_key(os.environ)
        public = key_public_half(key)
        if args.command == "public-key":
            say(public)
        elif args.command == "check":
            check(args.folder, args.version, args.commit, public)
        elif args.command == "take":
            take(args.folder, args.keep, args.version, args.commit, public)
        else:
            join(args.keep, args.stage, key, public)
    except ReleaseError as error:
        print(f"error: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
