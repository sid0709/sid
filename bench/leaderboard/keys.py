"""The keys runs are paid with, read without starting the app again. A key the shell already set is left as it is.

The model keys are the ones the person saved in Sid's own Settings, which Sid keeps in the system's credential store
(an earlier Sid kept them in `.env` in its data folder): they are entered once, in the app. `keys.env` in the data folder
of this site holds only what Sid does not keep."""

from __future__ import annotations

import base64
import codecs
import hashlib
import os
import subprocess
import sys
import time
from pathlib import Path

# What Sid's Settings saves, and what it does not.
SIDS = ("OPENROUTER_API_KEY", "OPENAI_API_KEY")
FILED = ("GOOGLE_API_KEY", "HF_TOKEN")
KEYS = (*SIDS, *FILED)


# The credential store's items: one service, and one account for each provider of each data folder.
SERVICE = "org.sid.browser.model-key"
PROVIDERS = {"OPENROUTER_API_KEY": "openrouter", "OPENAI_API_KEY": "openai"}
# What the store said of an account, and until when that stands.
ASKED: dict[str, tuple[float, str | None]] = {}


def item_name(folder: Path, name: str, system: str = sys.platform) -> str:
    """The account Sid keeps a data folder's key under: a fingerprint of the folder's canonical path
    (`model_key_account`, crates/desktop/src/private_data/keychain.rs)."""
    path = os.path.realpath(folder)
    if system == "win32":  # As Rust's `canonicalize` writes it.
        path = "\\\\?\\" + ("UNC" + path[1:] if path.startswith("\\\\") else path)
    print_ = base64.urlsafe_b64encode(hashlib.sha256(os.fsencode(path)).digest()).rstrip(b"=")
    return f"{print_.decode()}:{PROVIDERS[name]}"


def credential(target: str) -> str | None:
    """A generic credential of Windows Credential Manager."""
    import ctypes
    from ctypes import wintypes

    class Credential(ctypes.Structure):
        _fields_ = [("Flags", wintypes.DWORD), ("Type", wintypes.DWORD), ("TargetName", wintypes.LPWSTR),
                    ("Comment", wintypes.LPWSTR), ("LastWritten", wintypes.FILETIME),
                    ("CredentialBlobSize", wintypes.DWORD), ("CredentialBlob", ctypes.c_void_p),
                    ("Persist", wintypes.DWORD), ("AttributeCount", wintypes.DWORD), ("Attributes", ctypes.c_void_p),
                    ("TargetAlias", wintypes.LPWSTR), ("UserName", wintypes.LPWSTR)]

    advapi = ctypes.WinDLL("advapi32")
    advapi.CredReadW.argtypes = [wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD,
                                 ctypes.POINTER(ctypes.POINTER(Credential))]
    advapi.CredFree.argtypes = [ctypes.c_void_p]
    found = ctypes.POINTER(Credential)()
    if not advapi.CredReadW(target, 1, 0, ctypes.byref(found)):  # 1: a generic credential.
        return None
    try:
        item = found.contents
        return ctypes.string_at(item.CredentialBlob, item.CredentialBlobSize).decode("utf-8", errors="replace")
    finally:
        advapi.CredFree(found)


def asked(account: str, system: str = sys.platform) -> tuple[str | None, float]:
    """The account's key, and for how many seconds not to ask again. macOS may show a prompt, once: a refusal stands."""
    if system == "win32":
        return credential(f"{SERVICE}/{account}"), 0
    command = (["security", "find-generic-password", "-s", SERVICE, "-a", account, "-w"] if system == "darwin"
               else ["secret-tool", "lookup", "service", SERVICE, "account", account])
    try:
        done = subprocess.run(command, capture_output=True, text=True, timeout=60)
    except (OSError, subprocess.TimeoutExpired):
        return None, float("inf")
    if done.returncode == 0:
        return done.stdout.strip() or None, 30
    # `security` says 44 and `secret-tool` 1 when there is no such item.
    return None, 30 if done.returncode == (44 if system == "darwin" else 1) else float("inf")


def stored(folder: Path) -> dict[str, str]:
    """The model keys the credential store keeps for the data folder `folder`."""
    found = {}
    for name in SIDS:
        account = item_name(folder, name)
        until, key = ASKED.get(account, (0.0, None))
        if time.monotonic() >= until:
            key, wait = asked(account)
            ASKED[account] = (time.monotonic() + wait, key)
        if key:
            found[name] = key
    return found


def sid_keys_file(env, system: str = sys.platform) -> Path | None:
    """The `.env` in the data folder of the person's own Sid (`data_dir` in the app): a line written there by hand
    comes before the credential store's key."""
    if system == "win32":
        base = env.get("LOCALAPPDATA")
        return Path(base) / "SID/.env" if base else None
    home = env.get("HOME")
    if system == "darwin":
        return Path(home) / "Library/Application Support/SID/.env" if home else None
    data = env.get("XDG_DATA_HOME") or (home and f"{home}/.local/share")
    return Path(data) / "sid/.env" if data else None


TEMPLATE = """# Keys for Sid Bench that Sid does not keep. Fill in the ones you need and save.
# The OpenRouter and OpenAI keys are not set here: save them in Sid's Settings.
# This file holds secrets: keep it out of every repository.

# Bot protection's judge.
GOOGLE_API_KEY=

# To download GAIA and Online-Mind2Web, after accepting their terms on Hugging Face.
HF_TOKEN=
"""


def parsed(text: str) -> dict[str, str]:
    """The keys a file gives a value; comments, empty values and other names are left out."""
    found = {}
    for line in text.splitlines():
        name, separator, value = line.strip().removeprefix("export ").partition("=")
        value = value.strip().strip("\"'")
        if separator and name.strip() in KEYS and value:
            found[name.strip()] = value
    return found


def read(path: Path) -> str:
    """The file's text, as Notepad or PowerShell may have written it."""
    try:
        data = path.read_bytes()
    except OSError:
        return ""
    utf16 = data.startswith((codecs.BOM_UTF16_LE, codecs.BOM_UTF16_BE))
    return data.decode("utf-16" if utf16 else "utf-8-sig", errors="replace")


class Keys:
    """Puts the files' keys into an environment, and takes back the ones that left them."""

    def __init__(self, path: Path, env, sid: Path | None = None, store=lambda folder: {}):
        self.path, self.env, self.sid, self.store = path, env, sid, store
        self.given: set[str] = set()

    def prepare(self) -> None:
        """Makes the empty file to fill in, when there is none."""
        if not self.path.exists():
            self.path.parent.mkdir(parents=True, exist_ok=True)
            self.path.write_text(TEMPLATE, encoding="utf-8")

    def load(self) -> None:
        saved = {**self.store(self.sid.parent), **parsed(read(self.sid))} if self.sid else {}
        filed = parsed(read(self.path))
        found = {**{name: saved[name] for name in SIDS if name in saved},
                 **{name: filed[name] for name in FILED if name in filed}}
        for name in KEYS:
            if self.env.get(name) and name not in self.given:
                continue
            if name in found:
                self.env[name] = found[name]
                self.given.add(name)
            elif name in self.given:
                self.env.pop(name, None)
                self.given.discard(name)
