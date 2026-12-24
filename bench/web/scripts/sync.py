#!/usr/bin/env python3
"""Brings the leaderboard into the web app from its one source, `../leaderboard`, so that the app and the canvas cannot
drift apart: the published scores, the stylesheet, Sid's design tokens and the code that ranks and words the rows.

    python bench/web/scripts/sync.py [--sid <sid checkout>]
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

WEB = Path(__file__).resolve().parent.parent
LEADERBOARD = WEB.parent / "leaderboard"
sys.path.insert(0, str(LEADERBOARD))

import boards  # noqa: E402
import tokens  # noqa: E402

# What the app takes from the canvas's code.
NAMES = ("summary", "sidRow", "title", "ranked", "shown", "plotted", "money", "TEXT", "NOTES_KO", "SETTINGS_KO", "MAKERS",
         "rowView", "ICONS", "PAGE", "STORE", "LANG", "percent", "boardWords")


def shared_code(folder: Path = LEADERBOARD) -> str:
    """The canvas's scripts as one module. `logic.js` gives only what stands before its component."""

    def read(name: str) -> str:
        return (folder / name).read_text(encoding="utf-8")

    logic = read("design/logic.js")
    if "class Component" not in logic:
        raise SystemExit("design/logic.js has no `class Component` to stop at.")
    code = "\n".join([read("model.js"), read("design/i18n.js"), read("design/row.js"), logic.split("class Component", 1)[0]])
    code = re.sub(r"^if \(typeof module !== 'undefined'\).*$", "", code, flags=re.M)
    return f"// Made by scripts/sync.py from ../leaderboard. Do not edit.\n{code}\nexport {{ {', '.join(NAMES)} }};\n"


def token_rules(sid: Path) -> str:
    crate = sid / "crates/design-tokens"
    if not (crate / "src/themes.rs").is_file():
        raise SystemExit(f"Sid's design tokens are not at {crate}. Name the sid checkout with --sid.")
    return tokens.rules(crate)


def arguments(given: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--sid", type=Path, default=WEB.parents[1], help="the sid checkout with the tokens")
    parser.add_argument("--out", type=Path, default=WEB / "src/generated")
    return parser.parse_args(given)


def main(asked: argparse.Namespace) -> int:
    asked.out.mkdir(parents=True, exist_ok=True)
    made = {
        "leaderboard.js": shared_code(),
        "boards.json": json.dumps(boards.load(), ensure_ascii=False, separators=(",", ":")),
        "style.css": (LEADERBOARD / "design/style.css").read_text(encoding="utf-8"),
        "tokens.css": token_rules(asked.sid.expanduser()),
    }
    for name, text in made.items():
        path = asked.out / name
        # Left alone when it is as it was, so that a running app does not reload for nothing.
        if not path.exists() or path.read_text(encoding="utf-8") != text:
            path.write_text(text, encoding="utf-8", newline="\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(arguments()))
