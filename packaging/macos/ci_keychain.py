#!/usr/bin/env python3
"""Puts a Developer ID certificate into a temporary keychain for a CI run, and removes it again.

A hosted release job (the former `package` job of .github/workflows/ci.yml, removed on 2026-12-20) runs `ci_keychain.py import` first. It does nothing and succeeds when the
certificate secrets are not there, so a fork or an owner without a Developer ID still gets an (ad-hoc signed) build; when they
are there it makes a throw-away keychain, imports the certificate, lets codesign use it without a prompt, finds the
identity, and writes SID_SIGN_IDENTITY and SID_SIGN_KEYCHAIN to $GITHUB_ENV for the build step. `cleanup` deletes the
keychain and the certificate file; the job runs it whatever happened.

    APPLE_CERT_P12_BASE64   the certificate with its private key, a .p12 file, as base64
    APPLE_CERT_PASSWORD     its password
    APPLE_TEAM_ID           optional: picks the identity of that team when the p12 holds more than one

Notarization secrets are not handled here: that job passes them to the build step in its own environment, where signing.py reads
them (SID_NOTARY_*), so that no secret is copied into $GITHUB_ENV.
"""
from __future__ import annotations

import argparse
import base64
import binascii
import os
import re
import secrets
import subprocess
import sys
from pathlib import Path
from typing import Callable, List, Mapping, Optional, Sequence

KEYCHAIN_NAME = "sid-build.keychain-db"
TIMEOUT_SECONDS = "21600"


def create_commands(keychain: Path, password: str) -> List[List[str]]:
    return [
        ["security", "create-keychain", "-p", password, str(keychain)],
        ["security", "set-keychain-settings", "-lut", TIMEOUT_SECONDS, str(keychain)],
        ["security", "unlock-keychain", "-p", password, str(keychain)],
    ]


def import_commands(keychain: Path, p12: Path, p12_password: str, password: str) -> List[List[str]]:
    return [
        ["security", "import", str(p12), "-k", str(keychain), "-P", p12_password, "-f", "pkcs12",
         "-T", "/usr/bin/codesign", "-T", "/usr/bin/security"],
        # Lets codesign use the key without a dialog, which nobody is there to answer.
        ["security", "set-key-partition-list", "-S", "apple-tool:,apple:,codesign:", "-s", "-k", password, str(keychain)],
    ]


def search_list_command(keychain: Path, existing: Sequence[str]) -> List[str]:
    """Puts the new keychain first in the user's search list, so that codesign finds it."""
    return ["security", "list-keychains", "-d", "user", "-s", str(keychain), *existing]


def find_identity_command(keychain: Path) -> List[str]:
    return ["security", "find-identity", "-v", "-p", "codesigning", str(keychain)]


def parse_identities(output: str) -> List[str]:
    """The names of the valid code-signing identities in the output of `security find-identity -v`."""
    return re.findall(r'^\s*\d+\)\s+[0-9A-F]{40}\s+"([^"]+)"', output, re.MULTILINE)


def choose_identity(names: Sequence[str], team_id: str = "") -> str:
    """The Developer ID Application identity (of `team_id` when given), or "" when there is none."""
    candidates = [name for name in names if name.startswith("Developer ID Application:")]
    if team_id:
        candidates = [name for name in candidates if f"({team_id})" in name]
    return candidates[0] if candidates else ""


def cleanup_commands(keychain: Path) -> List[List[str]]:
    return [["security", "delete-keychain", str(keychain)]]


def run_capture(command: Sequence[str]) -> str:
    result = subprocess.run(list(command), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, universal_newlines=True)
    if result.returncode != 0:
        # The command line may hold a password: say which tool failed, not its arguments.
        raise SystemExit(f"{' '.join(command[:2])} failed:\n" + "\n".join(result.stdout.strip().splitlines()[-8:]))
    return result.stdout


def github_env_lines(identity: str, keychain: Path) -> List[str]:
    return [f"SID_SIGN_IDENTITY={identity}", f"SID_SIGN_KEYCHAIN={keychain}"]


def do_import(env: Mapping[str, str], runner_temp: Path, run: Callable[[Sequence[str]], str] = run_capture,
              say: Callable[[str], None] = print) -> Optional[List[str]]:
    """Returns the lines for $GITHUB_ENV, or None when there is no certificate to import."""
    encoded = (env.get("APPLE_CERT_P12_BASE64") or "").strip()
    p12_password = env.get("APPLE_CERT_PASSWORD") or ""
    if not encoded:
        say("No Developer ID certificate in the secrets: the app will be signed ad hoc.")
        return None
    if not p12_password:
        say("::warning::APPLE_CERT_P12_BASE64 is set but APPLE_CERT_PASSWORD is not: signing ad hoc.")
        return None
    try:
        data = base64.b64decode(encoded, validate=False)
    except (binascii.Error, ValueError):
        say("::warning::APPLE_CERT_P12_BASE64 is not base64: signing ad hoc.")
        return None
    if not data:
        say("::warning::APPLE_CERT_P12_BASE64 is empty: signing ad hoc.")
        return None
    keychain = runner_temp / KEYCHAIN_NAME
    password = secrets.token_hex(24)
    p12 = runner_temp / "sid-developer-id.p12"
    descriptor = os.open(p12, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(descriptor, "wb") as file:
        file.write(data)
    try:
        for command in create_commands(keychain, password):
            run(command)
        for command in import_commands(keychain, p12, p12_password, password):
            run(command)
    finally:
        p12.unlink(missing_ok=True)
    existing = [line.strip().strip('"') for line in run(["security", "list-keychains", "-d", "user"]).splitlines() if line.strip()]
    run(search_list_command(keychain, existing))
    identity = choose_identity(parse_identities(run(find_identity_command(keychain))), (env.get("APPLE_TEAM_ID") or "").strip())
    if not identity:
        say("::warning::The certificate has no valid Developer ID Application identity (or none of the team): signing ad hoc.")
        run(cleanup_commands(keychain)[0])
        return None
    say(f"Signing with {identity}")
    return github_env_lines(identity, keychain)


def do_cleanup(env: Mapping[str, str], runner_temp: Path, run: Callable[[Sequence[str]], str] = run_capture) -> None:
    keychain = Path(env.get("SID_SIGN_KEYCHAIN") or runner_temp / KEYCHAIN_NAME)
    (runner_temp / "sid-developer-id.p12").unlink(missing_ok=True)
    key = Path(env.get("SID_NOTARY_KEY_PATH") or "")
    if key.name == "sid-notary-key.p8":
        key.unlink(missing_ok=True)
    if keychain.exists():
        try:
            for command in cleanup_commands(keychain):
                run(command)
        except SystemExit as error:
            print(f"warning: {error}", file=sys.stderr)


def write_notary_key(env: Mapping[str, str], runner_temp: Path, say: Callable[[str], None] = print) -> Optional[List[str]]:
    """Writes the App Store Connect API key (APPLE_API_KEY_P8_BASE64) to a file for notarytool and returns the $GITHUB_ENV
    line for its path; the key id and issuer travel as plain variables of the build step."""
    encoded = (env.get("APPLE_API_KEY_P8_BASE64") or "").strip()
    if not encoded or not (env.get("APPLE_API_KEY_ID") or "").strip():
        return None
    try:
        data = base64.b64decode(encoded, validate=False)
    except (binascii.Error, ValueError):
        say("::warning::APPLE_API_KEY_P8_BASE64 is not base64: the app will not be notarized by API key.")
        return None
    path = runner_temp / "sid-notary-key.p8"
    descriptor = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(descriptor, "wb") as file:
        file.write(data)
    return [f"SID_NOTARY_KEY_PATH={path}"]


def append_github_env(lines: Sequence[str], env: Mapping[str, str]) -> None:
    target = env.get("GITHUB_ENV")
    if not target:
        print("\n".join(lines))
        return
    with open(target, "a", encoding="utf-8") as file:
        file.write("\n".join(lines) + "\n")


def main(argv: Optional[Sequence[str]] = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["import", "cleanup"])
    args = parser.parse_args(argv)
    runner_temp = Path(os.environ.get("RUNNER_TEMP") or os.environ.get("TMPDIR") or "/tmp")
    if args.command == "import":
        lines = do_import(os.environ, runner_temp) or []
        lines += (write_notary_key(os.environ, runner_temp) or []) if lines else []
        if lines:
            append_github_env(lines, os.environ)
        return 0
    do_cleanup(os.environ, runner_temp)
    return 0


if __name__ == "__main__":
    sys.exit(main())
