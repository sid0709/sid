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

# The default RFC 3161 time stamp servers. A signature without a time stamp stops being valid when the
# certificate expires; one with it stays valid.
DEFAULT_TIMESTAMP = "http://timestamp.digicert.com"
TRUSTED_SIGNING_TIMESTAMP = "http://timestamp.acs.microsoft.com"
# The files of a release folder that get a GPG signature (the Linux ones), besides SHA256SUMS.
GPG_SUFFIXES = (".tar.gz", ".deb", ".rpm", ".appimage", ".flatpak", ".tar.xz", ".zsync")
SIGN_ATTEMPTS = 3
RETRY_SECONDS = 5

# Settings that are secrets: shown as "set" or "not set", never as a value.
SECRET_NAMES = (
    "SID_WINDOWS_CERT_PFX_BASE64", "SID_WINDOWS_CERT_PASSWORD", "AZURE_CLIENT_SECRET",
    "SID_GPG_PRIVATE_KEY", "SID_GPG_PASSPHRASE",
)


class SignError(RuntimeError):
    """Signing was set up and failed."""


# ---- What is set up ----------------------------------------------------------------------------

def _get(env: Mapping[str, str], name: str) -> str:
    return (env.get(name) or "").strip()


def authenticode_config(env: Mapping[str, str]) -> Optional[Dict[str, str]]:
    """How to sign Windows files with what `env` holds, or None when nothing is set up.

    The result has "kind" ("pfx", "store" or "trusted") and the settings of that kind. A certificate
    file wins over a store entry, which wins over Trusted Signing: the most specific setting is the
    one somebody meant."""
    timestamp = _get(env, "SID_WINDOWS_TIMESTAMP_URL")
    pfx_base64, pfx_path = _get(env, "SID_WINDOWS_CERT_PFX_BASE64"), _get(env, "SID_WINDOWS_CERT_PFX")
    if pfx_base64 or pfx_path:
        return {
            "kind": "pfx",
            "pfx_base64": pfx_base64,
            "pfx_path": pfx_path,
            "password": _get(env, "SID_WINDOWS_CERT_PASSWORD"),
            "timestamp": timestamp or DEFAULT_TIMESTAMP,
        }
    thumbprint = _get(env, "SID_WINDOWS_CERT_SHA1")
    if thumbprint:
        return {
            "kind": "store",
            "thumbprint": thumbprint.replace(" ", "").replace(":", ""),
            "store": _get(env, "SID_WINDOWS_CERT_STORE") or "My",
            "machine": "1" if _get(env, "SID_WINDOWS_CERT_MACHINE") in ("1", "true", "yes") else "",
            "timestamp": timestamp or DEFAULT_TIMESTAMP,
        }
    endpoint = _get(env, "SID_TRUSTED_SIGNING_ENDPOINT")
    account = _get(env, "SID_TRUSTED_SIGNING_ACCOUNT")
    profile = _get(env, "SID_TRUSTED_SIGNING_PROFILE")
    if endpoint or account or profile:
        return {
            "kind": "trusted",
            "endpoint": endpoint,
            "account": account,
            "profile": profile,
            "dlib": _get(env, "SID_TRUSTED_SIGNING_DLIB"),
            "timestamp": timestamp or TRUSTED_SIGNING_TIMESTAMP,
        }
    return None


def authenticode_problems(config: Mapping[str, str], env: Mapping[str, str]) -> List[str]:
    """What is missing from a half-set-up Authenticode configuration, in words. Empty when it is whole."""
    problems: List[str] = []
    kind = config["kind"]
    if kind == "pfx":
        if config["pfx_base64"] and config["pfx_path"]:
            problems.append("set only one of SID_WINDOWS_CERT_PFX_BASE64 and SID_WINDOWS_CERT_PFX")
        if not config["password"]:
            problems.append("SID_WINDOWS_CERT_PASSWORD is not set")
        if config["pfx_path"] and not Path(config["pfx_path"]).is_file():
            problems.append(f"SID_WINDOWS_CERT_PFX does not point at a file: {config['pfx_path']}")
    elif kind == "trusted":
        for name, key in (("SID_TRUSTED_SIGNING_ENDPOINT", "endpoint"), ("SID_TRUSTED_SIGNING_ACCOUNT", "account"),
                          ("SID_TRUSTED_SIGNING_PROFILE", "profile"), ("SID_TRUSTED_SIGNING_DLIB", "dlib")):
            if not config[key]:
                problems.append(f"{name} is not set")
        if config["dlib"] and not Path(config["dlib"]).is_file():
            problems.append(f"SID_TRUSTED_SIGNING_DLIB does not point at a file: {config['dlib']}")
        for name in ("AZURE_TENANT_ID", "AZURE_CLIENT_ID", "AZURE_CLIENT_SECRET"):
            if not _get(env, name):
                problems.append(f"{name} is not set (the Azure service principal that signs)")
    return problems


def trusted_signing_metadata(config: Mapping[str, str]) -> str:
    """The text of the metadata file that Azure's signtool plug-in reads (/dmdf)."""
    return json.dumps({
        "Endpoint": config["endpoint"],
        "CodeSigningAccountName": config["account"],
        "CertificateProfileName": config["profile"],
    }, indent=2) + "\n"


def signtool_sign_command(signtool: str, config: Mapping[str, str], files: Sequence[str], *,
                          pfx: Optional[str] = None, metadata: Optional[str] = None) -> List[str]:
    """The `signtool sign` command line for `files`. `pfx` is the certificate file to use (for kind
    "pfx") and `metadata` the Trusted Signing metadata file (for kind "trusted")."""
    command = [signtool, "sign", "/fd", "SHA256", "/tr", config["timestamp"], "/td", "SHA256",
               "/d", "Sid", "/v"]
    kind = config["kind"]
    if kind == "pfx":
        if not pfx:
            raise SignError("No certificate file to sign with.")
        command += ["/f", pfx, "/p", config["password"]]
    elif kind == "store":
        command += ["/sha1", config["thumbprint"], "/s", config["store"]]
        if config.get("machine"):
            command.append("/sm")
    elif kind == "trusted":
        if not metadata:
            raise SignError("No Trusted Signing metadata file.")
        command += ["/dlib", config["dlib"], "/dmdf", metadata]
    else:
        raise SignError(f"Unknown signing kind {kind!r}.")
    return command + list(files)


def signtool_verify_command(signtool: str, files: Sequence[str]) -> List[str]:
    """`signtool verify /pa` for each file in one go: the default authenticode policy, with the time stamp."""
    return [signtool, "verify", "/pa", "/v", *files]


def masked(command: Sequence[str]) -> str:
    """A command line for the log, with the password that follows /p hidden."""
    shown: List[str] = []
    hide = False
    for part in command:
        shown.append("***" if hide else part)
        hide = part == "/p"
    return " ".join(shown)


# ---- Authenticode ------------------------------------------------------------------------------

def find_signtool(env: Optional[Mapping[str, str]] = None) -> Optional[str]:
    """signtool.exe: SID_SIGNTOOL, then PATH, then the newest Windows SDK under Program Files (x86)."""
    env = os.environ if env is None else env
    named = _get(env, "SID_SIGNTOOL")
    if named:
        return named if Path(named).is_file() else None
    found = shutil.which("signtool") or shutil.which("signtool.exe")
    if found:
        return found
    base = Path(env.get("ProgramFiles(x86)", r"C:\Program Files (x86)")) / "Windows Kits" / "10" / "bin"
    if base.is_dir():
        for version in sorted((entry for entry in base.iterdir() if entry.is_dir()), reverse=True):
            for architecture in ("x64", "arm64", "x86"):
                candidate = version / architecture / "signtool.exe"
                if candidate.is_file():
                    return str(candidate)
    return None


def _run(command: Sequence[str], *, input_text: Optional[str] = None, env: Optional[Mapping[str, str]] = None):
    return subprocess.run(list(command), input=input_text, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                          universal_newlines=True, env=dict(env) if env is not None else None)


def _retrying(action: Callable[[], "subprocess.CompletedProcess[str]"], what: str,
              attempts: int = SIGN_ATTEMPTS, pause: float = RETRY_SECONDS) -> None:
    """Runs `action` until it succeeds: time stamp servers fail now and then, and that should not cost a release."""
    last = ""
    for attempt in range(1, attempts + 1):
        result = action()
        if result.returncode == 0:
            return
        last = (result.stdout or "").strip()
        if attempt < attempts:
            print(f"{what} failed (attempt {attempt} of {attempts}); trying again in {pause:g} seconds.",
                  file=sys.stderr)
            time.sleep(pause)
    tail = "\n".join(last.splitlines()[-12:])
    raise SignError(f"{what} failed after {attempts} attempts:\n{tail}")


def sign_authenticode(paths: Sequence[object], env: Optional[Mapping[str, str]] = None) -> bool:
    """Signs the files with Authenticode. True when they were signed; False when no certificate is set up.

    Raises SignError when one is set up but signing fails (or is half set up: a missing password must
    not turn into an unsigned release)."""
    env = os.environ if env is None else env
    files = [str(path) for path in paths]
    config = authenticode_config(env)
    if config is None:
        return False
    if not files:
        return True
    problems = authenticode_problems(config, env)
    if problems:
        raise SignError("Authenticode signing is set up but incomplete: " + "; ".join(problems) + ".")
    for file in files:
        if not Path(file).is_file():
            raise SignError(f"{file} does not exist, so it cannot be signed.")
    signtool = find_signtool(env)
    if signtool is None:
        raise SignError("Authenticode signing is set up but signtool.exe was not found. Install the Windows SDK "
                        "(its signing tools), or set SID_SIGNTOOL to the path of signtool.exe.")
    with tempfile.TemporaryDirectory(prefix="sidsign") as scratch:
        pfx: Optional[str] = None
        metadata: Optional[str] = None
        if config["kind"] == "pfx":
            if config["pfx_path"]:
                pfx = config["pfx_path"]
            else:
                try:
                    data = base64.b64decode(config["pfx_base64"], validate=False)
                except (binascii.Error, ValueError):
                    raise SignError("SID_WINDOWS_CERT_PFX_BASE64 is not base64.")
                if not data:
                    raise SignError("SID_WINDOWS_CERT_PFX_BASE64 is empty.")
                pfx = str(Path(scratch) / "certificate.pfx")
                descriptor = os.open(pfx, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
                with os.fdopen(descriptor, "wb") as file:
                    file.write(data)
        elif config["kind"] == "trusted":
            metadata = str(Path(scratch) / "metadata.json")
            Path(metadata).write_text(trusted_signing_metadata(config))
        command = signtool_sign_command(signtool, config, files, pfx=pfx, metadata=metadata)
        print("signing: " + masked(command))
        _retrying(lambda: _run(command), "signtool sign")
    if not _get(env, "SID_SIGN_SKIP_VERIFY"):
        verify = signtool_verify_command(signtool, files)
        print("checking: " + " ".join(verify))
        result = _run(verify)
        if result.returncode != 0:
            tail = "\n".join((result.stdout or "").strip().splitlines()[-12:])
            raise SignError("The files were signed but `signtool verify /pa` does not accept them (a test "
                            "certificate is not trusted: set SID_SIGN_SKIP_VERIFY=1 for one):\n" + tail)
    return True


# ---- GPG ---------------------------------------------------------------------------------------

def gpg_config(env: Mapping[str, str]) -> Optional[Dict[str, str]]:
    """How to sign with GPG from `env`, or None when no key is set up."""
    key = _get(env, "SID_GPG_PRIVATE_KEY")
    key_id = _get(env, "SID_GPG_KEY_ID")
    if not key and not key_id:
        return None
    return {"private_key": key, "key_id": key_id, "passphrase": _get(env, "SID_GPG_PASSPHRASE")}


def armored_key_text(secret: str) -> str:
    """The armored key text from a secret that holds either the armor itself or base64 of it (a
    multi-line secret is often stored as base64)."""
    text = secret.strip()
    if text.startswith("-----BEGIN PGP"):
        return text if "\n" in text or "\\n" not in text else text.replace("\\n", "\n")
    try:
        decoded = base64.b64decode(text, validate=False).decode("utf-8")
    except (binascii.Error, ValueError, UnicodeDecodeError):
        raise SignError("SID_GPG_PRIVATE_KEY is neither an armored key nor base64 of one.")
    if not decoded.lstrip().startswith("-----BEGIN PGP"):
        raise SignError("SID_GPG_PRIVATE_KEY is neither an armored key nor base64 of one.")
    return decoded.strip()


def gpg_sign_command(gpg: str, *, output: str, path: str, key_id: str = "", home: str = "",
                     passphrase: bool = False) -> List[str]:
    """The gpg command line that writes a detached armored signature of `path` to `output`. With
    `passphrase`, gpg reads the passphrase from standard input (no prompt, nothing on the command line)."""
    command = [gpg, "--batch", "--yes", "--no-tty"]
    if home:
        command += ["--homedir", home]
    if passphrase:
        command += ["--pinentry-mode", "loopback", "--passphrase-fd", "0"]
    if key_id:
        command += ["--local-user", key_id]
    return command + ["--armor", "--detach-sign", "--output", output, path]


def gpg_verify_command(gpg: str, signature: str, path: str, home: str = "") -> List[str]:
    command = [gpg, "--batch", "--no-tty"]
    if home:
        command += ["--homedir", home]
    return command + ["--verify", signature, path]


def signature_name(path: object) -> str:
    return str(path) + ".asc"


def _gnupg_home() -> str:
    """A private folder for the throw-away keyring. gpg-agent's socket path must stay short, which the
    long per-user temp folder of macOS does not allow, so /tmp is preferred where it exists."""
    base = "/tmp" if os.name == "posix" and Path("/tmp").is_dir() else None
    home = tempfile.mkdtemp(prefix="sidgpg", dir=base)
    os.chmod(home, 0o700)
    return home


def sign_gpg(paths: Sequence[object], env: Optional[Mapping[str, str]] = None) -> bool:
    """Writes FILE.asc, a detached armored GPG signature, next to each file. True when all were signed;
    False when no key is set up. Raises SignError when one is set up and signing fails."""
    env = os.environ if env is None else env
    config = gpg_config(env)
    if config is None:
        return False
    files = [str(path) for path in paths]
    if not files:
        return True
    for file in files:
        if not Path(file).is_file():
            raise SignError(f"{file} does not exist, so it cannot be signed.")
    gpg = shutil.which(_get(env, "SID_GPG") or "gpg")
    if gpg is None:
        raise SignError("GPG signing is set up but the gpg command was not found.")
    home = ""
    clean_env = dict(os.environ if env is os.environ else env)
    try:
        if config["private_key"]:
            home = _gnupg_home()
            imported = _run([gpg, "--batch", "--no-tty", "--homedir", home, "--import"],
                            input_text=armored_key_text(config["private_key"]) + "\n", env=clean_env)
            if imported.returncode != 0:
                raise SignError("gpg could not import SID_GPG_PRIVATE_KEY:\n"
                                + "\n".join((imported.stdout or "").strip().splitlines()[-8:]))
        key_id = config["key_id"] or _first_secret_key(gpg, home, clean_env)
        if not key_id:
            raise SignError("GPG signing is set up but no secret key was found to sign with; set SID_GPG_KEY_ID.")
        for file in files:
            output = signature_name(file)
            command = gpg_sign_command(gpg, output=output, path=file, key_id=key_id, home=home,
                                       passphrase=bool(config["passphrase"]))
            print("signing: " + " ".join(command))
            result = _run(command, input_text=(config["passphrase"] + "\n") if config["passphrase"] else None,
                          env=clean_env)
            if result.returncode != 0:
                Path(output).unlink(missing_ok=True)
                raise SignError(f"gpg could not sign {file}:\n"
                                + "\n".join((result.stdout or "").strip().splitlines()[-8:]))
            check = _run(gpg_verify_command(gpg, output, file, home), env=clean_env)
            if check.returncode != 0:
                raise SignError(f"gpg wrote {output} but it does not verify:\n"
                                + "\n".join((check.stdout or "").strip().splitlines()[-8:]))
    finally:
        if home:
            _stop_agent(gpg, home, clean_env)
            shutil.rmtree(home, ignore_errors=True)
    return True


def _first_secret_key(gpg: str, home: str, env: Mapping[str, str]) -> str:
    """The long id of the first secret key in the keyring (the imported one, in a throw-away keyring)."""
    command = [gpg, "--batch", "--no-tty"]
    if home:
        command += ["--homedir", home]
    result = _run(command + ["--list-secret-keys", "--with-colons"], env=env)
    for line in (result.stdout or "").splitlines():
        parts = line.split(":")
        if parts and parts[0] == "fpr" and len(parts) > 9:
            return parts[9]
    return ""


def _stop_agent(gpg: str, home: str, env: Mapping[str, str]) -> None:
    """Stops the gpg-agent that gpg started for the throw-away keyring, so that nothing outlives it."""
    gpgconf = shutil.which("gpgconf")
    if gpgconf:
        _run([gpgconf, "--homedir", home, "--kill", "gpg-agent"], env=env)


def export_public_key(output: Path, env: Optional[Mapping[str, str]] = None) -> None:
    """Writes the public key that checks the signatures, armored, to `output`."""
    env = os.environ if env is None else env
    config = gpg_config(env)
    if config is None:
        raise SignError("No GPG key is set up (SID_GPG_PRIVATE_KEY or SID_GPG_KEY_ID).")
    gpg = shutil.which(_get(env, "SID_GPG") or "gpg")
    if gpg is None:
        raise SignError("The gpg command was not found.")
    home = ""
    clean_env = dict(os.environ if env is os.environ else env)
    try:
        if config["private_key"]:
            home = _gnupg_home()
            imported = _run([gpg, "--batch", "--no-tty", "--homedir", home, "--import"],
                            input_text=armored_key_text(config["private_key"]) + "\n", env=clean_env)
            if imported.returncode != 0:
                raise SignError("gpg could not import SID_GPG_PRIVATE_KEY.")
        key_id = config["key_id"] or _first_secret_key(gpg, home, clean_env)
        command = [gpg, "--batch", "--no-tty"] + (["--homedir", home] if home else [])
        result = _run(command + ["--armor", "--export", key_id], env=clean_env)
        if result.returncode != 0 or "BEGIN PGP PUBLIC KEY" not in (result.stdout or ""):
            raise SignError("gpg could not export the public key.")
        output.write_text(result.stdout)
    finally:
        if home:
            _stop_agent(gpg, home, clean_env)
            shutil.rmtree(home, ignore_errors=True)


def release_files_for_gpg(dist: Path) -> List[Path]:
    """The Linux files of a release folder (archives, packages, AppImage) and its SHA256SUMS, in order. The
    checksums come last, so that they are signed in the state the release is published in."""
    files = sorted(entry for entry in dist.iterdir()
                   if entry.is_file() and entry.suffix != ".asc" and entry.name.lower().startswith("sid-linux")
                   and entry.name.lower().endswith(GPG_SUFFIXES))
    sums = dist / "SHA256SUMS"
    if sums.is_file():
        files.append(sums)
    return files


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
