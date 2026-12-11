"""Authenticode signing with signtool (split out of packaging/sign.py, which re-exports these names)."""
from __future__ import annotations

import base64
import binascii
import json
import os
import shutil
import tempfile
from pathlib import Path
from typing import Dict, List, Mapping, Optional, Sequence

from sign_common import DEFAULT_TIMESTAMP, TRUSTED_SIGNING_TIMESTAMP, SignError, _get, _retrying, _run


# ---- What is set up ----------------------------------------------------------------------------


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
