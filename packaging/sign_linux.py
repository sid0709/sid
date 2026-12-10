"""GPG signing of the Linux release files (split out of packaging/sign.py, which re-exports these names)."""
from __future__ import annotations

import base64
import binascii
import os
import shutil
import tempfile
from pathlib import Path
from typing import Dict, List, Mapping, Optional, Sequence

from sign_common import GPG_SUFFIXES, SignError, _get, _run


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
