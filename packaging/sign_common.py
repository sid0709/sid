"""What the signing modules share: the error, the constants, the environment reader and the command runner.

Split out of packaging/sign.py, which stays the entry point and re-exports every name."""
from __future__ import annotations

import subprocess
import sys
import time
from typing import Callable, Mapping, Optional, Sequence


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


def _get(env: Mapping[str, str], name: str) -> str:
    return (env.get(name) or "").strip()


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
