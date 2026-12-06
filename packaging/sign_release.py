#!/usr/bin/env python3
"""Sign a release so the in-app updater can tell it came from Sid's release key.

The updater downloads the platform archive and SHA256SUMS from the GitHub release. SHA256SUMS comes
from the same place as the archive, so it only shows the download arrived whole. This signs it:
SHA256SUMS.sig holds the Ed25519 signature of the exact bytes of SHA256SUMS, as 64 raw bytes (not
text). The app is built with the matching public key (SID_UPDATE_PUBLIC_KEY, base64 of its 32 raw
bytes) and refuses an update whose signature does not check out. See docs/release.md.

  keygen [--out FILE]                make a private key (PEM) and print the public key for the build
  sign DIST_DIR [--key FILE]         write DIST_DIR/SHA256SUMS.sig next to DIST_DIR/SHA256SUMS
  verify DIST_DIR --public-key B64   check a signature the way the app does

Needs the `openssl` command, version 3 or later: `pkeyutl -sign -rawin` signs a file with Ed25519.
macOS's own /usr/bin/openssl is LibreSSL and cannot; `brew install openssl@3` (found at its Homebrew
path) or set OPENSSL to another openssl 3. Only the Python standard library is used besides it.
The private key is read from --key, or from the SID_UPDATE_SIGNING_KEY environment variable (the
PEM text, as a CI secret provides it). It is never printed or written outside a private temporary
folder.
"""
from __future__ import annotations

import argparse
import base64
import binascii
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[1]
CHECKSUMS = "SHA256SUMS"
SIGNATURE = "SHA256SUMS.sig"
KEY_ENV = "SID_UPDATE_SIGNING_KEY"
PUBLIC_ENV = "SID_UPDATE_PUBLIC_KEY"
# What precedes the 32 raw bytes of an Ed25519 public key in its DER (SubjectPublicKeyInfo) form.
SPKI_PREFIX = bytes.fromhex("302a300506032b6570032100")
KEY_BYTES = 32
SIGNATURE_BYTES = 64
OPENSSL_PLACES = [
    "/opt/homebrew/opt/openssl@3/bin/openssl",
    "/usr/local/opt/openssl@3/bin/openssl",
    r"C:\Program Files\Git\usr\bin\openssl.exe",
    r"C:\Program Files\OpenSSL-Win64\bin\openssl.exe",
]


def fail(message):
    raise SystemExit(message)


def find_openssl():
    """The first openssl that is version 3: $OPENSSL, the one on PATH, then the usual places."""
    names = [os.environ["OPENSSL"]] if os.environ.get("OPENSSL") else []
    names += ["openssl", *OPENSSL_PLACES]
    found = []
    for name in names:
        path = shutil.which(name)
        if not path:
            continue
        try:
            said = subprocess.run([path, "version"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                universal_newlines=True, timeout=30).stdout.strip()
        except (OSError, subprocess.TimeoutExpired):
            continue
        if said.startswith("OpenSSL 3."):
            return path
        found.append(f"  {path}: {said or 'no answer'}")
    fail("This needs OpenSSL 3 (for `openssl pkeyutl -sign -rawin`), and none was found.\n"
         + ("\n".join(found) + "\n" if found else "")
         + "macOS's /usr/bin/openssl is LibreSSL and cannot sign with Ed25519: `brew install openssl@3`,\n"
         "or set OPENSSL to the path of an OpenSSL 3 binary.")


def openssl_run(openssl, *args):
    """Runs openssl and returns its standard output, or stops with what it said."""
    result = subprocess.run([openssl, *args], stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    if result.returncode != 0:
        said = result.stderr.decode(errors="replace").strip()
        fail(f"openssl {args[0]} failed: {said or 'no message'}")
    return result.stdout


def public_key_b64(openssl, private_key):
    """The base64 of the 32 raw bytes of the Ed25519 public key that goes with a private key file."""
    der = openssl_run(openssl, "pkey", "-in", str(private_key), "-pubout", "-outform", "DER")
    if len(der) != len(SPKI_PREFIX) + KEY_BYTES or not der.startswith(SPKI_PREFIX):
        fail("That key is not an Ed25519 key.")
    return base64.b64encode(der[len(SPKI_PREFIX):]).decode()


def signature_is_good(openssl, public_b64, manifest, signature, scratch):
    """Whether `signature` is the Ed25519 signature of the bytes of `manifest` for the public key."""
    try:
        raw = base64.b64decode(public_b64.strip(), validate=True)
    except (binascii.Error, ValueError):
        fail("The public key is not base64.")
    if len(raw) != KEY_BYTES:
        fail(f"The public key is {len(raw)} bytes, not {KEY_BYTES}.")
    der = Path(scratch) / "public.der"
    der.write_bytes(SPKI_PREFIX + raw)
    checked = subprocess.run(
        ["" + openssl, "pkeyutl", "-verify", "-pubin", "-inkey", str(der), "-keyform", "DER",
         "-rawin", "-in", str(manifest), "-sigfile", str(signature)],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    return checked.returncode == 0


def private_key_file(path, scratch):
    """A readable file holding the private key: the one named, else the environment's, copied
    into the private temporary folder with owner-only permissions."""
    if path:
        if not Path(path).is_file():
            fail(f"No private key at {path}.")
        return Path(path)
    pem = os.environ.get(KEY_ENV, "").strip()
    if not pem:
        fail(f"Give the private key with --key FILE, or in the {KEY_ENV} environment variable.")
    if "\n" not in pem and "\\n" in pem:
        pem = pem.replace("\\n", "\n")  # a secret pasted onto one line
    key = Path(scratch) / "signing-key.pem"
    descriptor = os.open(key, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
    with os.fdopen(descriptor, "w") as file:
        file.write(pem + "\n")
    return key


def keygen(args):
    openssl = find_openssl()
    out = Path(args.out)
    if out.exists():
        fail(f"{out} already exists, so it was left alone.")
    if out.resolve().is_relative_to(ROOT):
        fail(f"{out} is inside this repository. Choose a place outside it, so the key is never committed.")
    out.parent.mkdir(parents=True, exist_ok=True)
    os.close(os.open(out, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600))
    try:
        openssl_run(openssl, "genpkey", "-algorithm", "ed25519", "-out", str(out))
        os.chmod(out, 0o600)
        public = public_key_b64(openssl, out)
    except BaseException:
        out.unlink()
        raise
    print(f"Private key: {out}\n"
          "Keep it secret and keep a backup. Anyone who has it can publish updates that every Sid with the\n"
          "matching public key will install. Never commit it.\n\n"
          f"Public key (SID_UPDATE_PUBLIC_KEY, built into the app):\n  {public}\n\n"
          "For GitHub Actions:\n"
          f"  gh secret set {KEY_ENV} < {out}\n"
          f"  gh variable set {PUBLIC_ENV} --body {public}")


def sign(args):
    openssl = find_openssl()
    dist = Path(args.dist)
    manifest = dist / CHECKSUMS
    if not manifest.is_file():
        fail(f"{manifest} does not exist. Build the release first (python3 packaging/build.py).")
    if manifest.stat().st_size == 0:
        fail(f"{manifest} is empty.")
    with tempfile.TemporaryDirectory() as scratch:
        key = private_key_file(args.key, scratch)
        public = public_key_b64(openssl, key)
        expected = (args.public_key or os.environ.get(PUBLIC_ENV, "")).strip()
        if expected and expected != public:
            fail("The signing key does not match the public key this release was built with\n"
                 f"  signing key: {public}\n  built with:  {expected}\n"
                 "Apps built with the second would refuse every update signed with the first.")
        made = Path(scratch) / SIGNATURE
        openssl_run(openssl, "pkeyutl", "-sign", "-inkey", str(key), "-rawin", "-in", str(manifest),
            "-out", str(made))
        signature = made.read_bytes()
        if len(signature) != SIGNATURE_BYTES:
            fail(f"openssl made a {len(signature)}-byte signature, not {SIGNATURE_BYTES}.")
        if not signature_is_good(openssl, public, manifest, made, scratch):
            fail("The signature that was just made does not verify; nothing was written.")
        target = dist / SIGNATURE
        partial = dist / (SIGNATURE + ".partial")
        partial.write_bytes(signature)
        partial.replace(target)
    print(f"Signed {manifest} with the key {public}\nWrote {target}")
    if not expected:
        print(f"Note: no public key was given (--public-key or {PUBLIC_ENV}), so it was not checked\n"
              "that this is the key the apps were built with.", file=sys.stderr)


def verify(args):
    openssl = find_openssl()
    dist = Path(args.dist)
    manifest, signature = dist / CHECKSUMS, dist / SIGNATURE
    for file in (manifest, signature):
        if not file.is_file():
            fail(f"{file} does not exist.")
    public = (args.public_key or os.environ.get(PUBLIC_ENV, "")).strip()
    if not public:
        fail(f"Give the public key with --public-key or {PUBLIC_ENV}.")
    size = signature.stat().st_size
    if size != SIGNATURE_BYTES:
        fail(f"{signature} is {size} bytes. The app accepts only a {SIGNATURE_BYTES}-byte signature.")
    with tempfile.TemporaryDirectory() as scratch:
        if not signature_is_good(openssl, public, manifest, signature, scratch):
            fail(f"{signature} is not a signature of {manifest} by that key.")
    print(f"{signature} is a good signature of {manifest}.")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    make = commands.add_parser("keygen", help="make a private key and print the public key")
    make.add_argument("--out", default="sid-update-signing-key.pem", help="where to write the PEM (outside this repository)")
    make.set_defaults(run=keygen)
    signer = commands.add_parser("sign", help="write SHA256SUMS.sig beside SHA256SUMS")
    signer.add_argument("dist", help="the folder with SHA256SUMS, such as target/dist/<version>")
    signer.add_argument("--key", help=f"the private key PEM; default: the {KEY_ENV} environment variable")
    signer.add_argument("--public-key", help=f"fail unless the key matches this; default: ${PUBLIC_ENV}")
    signer.set_defaults(run=sign)
    checker = commands.add_parser("verify", help="check SHA256SUMS.sig against a public key")
    checker.add_argument("dist", help="the folder with SHA256SUMS and SHA256SUMS.sig")
    checker.add_argument("--public-key", help=f"base64 public key; default: ${PUBLIC_ENV}")
    checker.set_defaults(run=verify)
    args = parser.parse_args()
    args.run(args)


if __name__ == "__main__":
    main()
