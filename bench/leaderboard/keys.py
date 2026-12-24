"""The keys runs are paid with, read without starting the app again. A key the shell already set is left as it is.

The model keys are the ones the person saved in Sid's own Settings, which Sid keeps in `.env` in its data folder: they
are entered once, in the app. `keys.env` in the data folder of this site holds only what Sid does not keep."""

from __future__ import annotations

import codecs
import sys
from pathlib import Path

# What Sid's Settings saves, and what it does not.
SIDS = ("OPENROUTER_API_KEY", "OPENAI_API_KEY")
FILED = ("GOOGLE_API_KEY", "HF_TOKEN")
KEYS = (*SIDS, *FILED)


def sid_keys_file(env, system: str = sys.platform) -> Path | None:
    """Where the person's own Sid keeps the model keys saved in its Settings (`data_dir` in the app)."""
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

    def __init__(self, path: Path, env, sid: Path | None = None):
        self.path, self.env, self.sid = path, env, sid
        self.given: set[str] = set()

    def prepare(self) -> None:
        """Makes the empty file to fill in, when there is none."""
        if not self.path.exists():
            self.path.parent.mkdir(parents=True, exist_ok=True)
            self.path.write_text(TEMPLATE, encoding="utf-8")

    def load(self) -> None:
        saved = parsed(read(self.sid)) if self.sid else {}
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
