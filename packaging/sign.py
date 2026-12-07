#!/usr/bin/env python3
"""Signing hooks for Sid's Windows and Linux release files. No key or certificate lives in the repo.

Two functions are the hooks that the installer scripts call (packaging/windows/*, packaging/linux/*):

    sign_authenticode(paths) -> bool   Authenticode, with signtool
    sign_gpg(paths) -> bool            a detached, ASCII-armored GPG signature, FILE.asc, next to each file

Both take a list of paths and decide from the environment what to sign with. They return True when
every file was signed, and False when nothing is set up (an unsigned build is never an error, so the
installer scripts say "not signed" and go on). When something IS set up and signing fails, they raise
SignError: a release that was meant to be signed must not come out unsigned by accident.

The macOS bundle is signed and notarized by packaging/macos/ (SID_SIGN_IDENTITY and friends), and the
update manifest by packaging/sign_release.py (an Ed25519 signature that the app checks); this file
adds the formats that the platforms' own tools check.

Command line:

    python3 packaging/sign.py status                    what is set up (names only; a secret is never printed)
    python3 packaging/sign.py authenticode FILE...      sign Windows files (.exe, .dll, .msi)
    python3 packaging/sign.py gpg FILE...               write FILE.asc for each file
    python3 packaging/sign.py gpg-dist DIST_DIR         sign the Linux files of a release folder and its SHA256SUMS
    python3 packaging/sign.py gpg-public --out FILE     write the public key that checks those signatures

Windows (Authenticode), one of:
    a certificate file    SID_WINDOWS_CERT_PFX_BASE64 (base64 of the .pfx, as a CI secret holds it) or
                          SID_WINDOWS_CERT_PFX (a path), with SID_WINDOWS_CERT_PASSWORD
    a certificate in a store   SID_WINDOWS_CERT_SHA1 (the thumbprint); SID_WINDOWS_CERT_STORE (default My);
                          SID_WINDOWS_CERT_MACHINE=1 for the machine store
    Azure Trusted Signing SID_TRUSTED_SIGNING_ENDPOINT, SID_TRUSTED_SIGNING_ACCOUNT,
                          SID_TRUSTED_SIGNING_PROFILE, SID_TRUSTED_SIGNING_DLIB (the path of
                          Azure.CodeSigning.Dlib.dll), and the service principal in AZURE_TENANT_ID,
                          AZURE_CLIENT_ID and AZURE_CLIENT_SECRET
    optional              SID_WINDOWS_TIMESTAMP_URL (an RFC 3161 server), SID_SIGNTOOL (the path of signtool.exe),
                          SID_SIGN_SKIP_VERIFY=1 (do not run `signtool verify /pa` afterwards, for a test certificate)

Linux (GPG):
    SID_GPG_PRIVATE_KEY   the secret key, armored or as base64 of the armored text; it is imported into a
                          throw-away keyring and never written anywhere else
    SID_GPG_PASSPHRASE    its passphrase, when it has one
    SID_GPG_KEY_ID        which key signs (default: the imported one). Without SID_GPG_PRIVATE_KEY, a key
                          already in the person's own keyring is used, so a release can be signed by hand.

Only the Python standard library is used.
"""
from __future__ import annotations

import argparse
import base64
import binascii
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Callable, Dict, List, Mapping, Optional, Sequence

ROOT = Path(__file__).resolve().parents[1]

# The parts live in sibling modules; the folder goes on sys.path so that they import when this file is loaded
# by path (packaging/windows and packaging/linux do that) and not only when it is run from its own folder.
sys.path.insert(0, str(Path(__file__).resolve().parent))
from sign_common import (  # noqa: E402,F401
    DEFAULT_TIMESTAMP, GPG_SUFFIXES, RETRY_SECONDS, SECRET_NAMES, SIGN_ATTEMPTS, TRUSTED_SIGNING_TIMESTAMP,
    SignError, _get, _retrying, _run,
)
from sign_windows import (  # noqa: E402,F401
    authenticode_config, authenticode_problems, find_signtool, masked, sign_authenticode,
    signtool_sign_command, signtool_verify_command, trusted_signing_metadata,
)
from sign_linux import (  # noqa: E402,F401
    _first_secret_key, _gnupg_home, _stop_agent, armored_key_text, export_public_key, gpg_config,
    gpg_sign_command, gpg_verify_command, release_files_for_gpg, sign_gpg, signature_name,
)


# ---- Status and command line -------------------------------------------------------------------

def status_lines(env: Mapping[str, str]) -> List[str]:
    """What is set up for each platform, by name. A secret is reported as set or not, never shown."""
    def flag(name: str) -> str:
        return "set" if _get(env, name) else "not set"

    lines = ["macOS (packaging/macos, run by packaging/build.py):"]
    lines.append(f"  SID_SIGN_IDENTITY: {flag('SID_SIGN_IDENTITY')}  (without it the app is signed ad hoc)")
    notary = [name for name in ("SID_NOTARY_PROFILE", "SID_NOTARY_KEY_PATH", "SID_NOTARY_KEY_ID", "SID_NOTARY_ISSUER",
                                "SID_NOTARY_APPLE_ID", "SID_NOTARY_PASSWORD", "SID_NOTARY_TEAM_ID") if _get(env, name)]
    lines.append("  notarization: " + (", ".join(notary) if notary else "not set up"))
    config = authenticode_config(env)
    lines.append("Windows (Authenticode):")
    if config is None:
        lines.append("  not set up: no certificate, no store entry, no Trusted Signing")
    else:
        problems = authenticode_problems(config, env)
        lines.append(f"  {config['kind']}" + ("" if not problems else " (incomplete: " + "; ".join(problems) + ")"))
        lines.append("  signtool: " + (find_signtool(env) or "not found"))
    lines.append("Linux (GPG):")
    gpg = gpg_config(env)
    if gpg is None:
        lines.append("  not set up (SID_GPG_PRIVATE_KEY or SID_GPG_KEY_ID)")
    else:
        lines.append(f"  private key: {flag('SID_GPG_PRIVATE_KEY')}, key id: {flag('SID_GPG_KEY_ID')}, "
                     f"passphrase: {flag('SID_GPG_PASSPHRASE')}")
        lines.append("  gpg: " + (shutil.which(_get(env, "SID_GPG") or "gpg") or "not found"))
    lines.append("Updates (packaging/sign_release.py):")
    lines.append(f"  SID_UPDATE_SIGNING_KEY: {flag('SID_UPDATE_SIGNING_KEY')}, "
                 f"SID_UPDATE_PUBLIC_KEY: {flag('SID_UPDATE_PUBLIC_KEY')}")
    return lines


def main(argv: Optional[Sequence[str]] = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("status", help="what is set up")
    for name, help_text in (("authenticode", "sign Windows files"), ("gpg", "write FILE.asc for each file")):
        sub = commands.add_parser(name, help=help_text)
        sub.add_argument("files", nargs="+")
    dist = commands.add_parser("gpg-dist", help="sign the Linux files of a release folder and its SHA256SUMS")
    dist.add_argument("dist")
    public = commands.add_parser("gpg-public", help="write the public key")
    public.add_argument("--out", required=True)
    args = parser.parse_args(argv)
    try:
        if args.command == "status":
            print("\n".join(status_lines(os.environ)))
            return 0
        if args.command == "authenticode":
            if sign_authenticode(args.files):
                return 0
            print("Not signed: no Authenticode certificate is set up (python3 packaging/sign.py status).",
                  file=sys.stderr)
            return 3
        if args.command == "gpg":
            if sign_gpg(args.files):
                return 0
            print("Not signed: no GPG key is set up (python3 packaging/sign.py status).", file=sys.stderr)
            return 3
        if args.command == "gpg-dist":
            folder = Path(args.dist)
            if not folder.is_dir():
                raise SignError(f"{folder} is not a folder.")
            files = release_files_for_gpg(folder)
            if not files:
                print(f"Nothing to sign in {folder}.")
                return 0
            if sign_gpg(files):
                print("Signed: " + ", ".join(path.name for path in files))
                return 0
            print("Not signed: no GPG key is set up (python3 packaging/sign.py status).", file=sys.stderr)
            return 3
        if args.command == "gpg-public":
            export_public_key(Path(args.out))
            print(f"Wrote {args.out}")
            return 0
    except SignError as error:
        print(f"sign.py: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
