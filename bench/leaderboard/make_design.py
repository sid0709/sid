#!/usr/bin/env python3
"""Writes the leaderboard as a Design canvas: the published scores, Sid's runs, and Sid's own Astryx tokens.

    python bench/leaderboard/make_design.py --out <folder> --fonts <fonts.json> [--results <run folder>]

`<folder>` gets `project/Main.dc.html` and `project/canvas.json`, which is what the canvas takes. `<fonts.json>` maps each
weight of Figtree (400, 500, 600, 700) to the address its file was uploaded to. `--results` takes `results.json` files of
`bu_bench.py`, or folders that hold them; only a run's summary goes into the page, never its tasks, answers or errors.
The canvas can also take a run by hand, with its "Add your run" button.
"""

from __future__ import annotations

import argparse
import json
from datetime import date, datetime, timezone
from pathlib import Path

import boards
import tokens

HERE = Path(__file__).resolve().parent
REPOSITORY = HERE.parents[1]
# The same list as `SUMMARY` in model.js: what is kept of a run.
SUMMARY = ("driving", "app", "harness", "tasks", "scored", "score", "whole", "cost_per_task", "median_seconds")
TITLE = "Sid Bench leaderboard"
SIZE = {"w": 1440, "h": 2400}


def arguments(given: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--out", type=Path, required=True, help="the folder to write the canvas's files in")
    parser.add_argument("--fonts", type=Path, required=True, help="a JSON object: weight to uploaded address")
    parser.add_argument("--results", type=Path, nargs="*", default=[], help="results.json files, or folders with them")
    parser.add_argument("--sid", type=Path, default=REPOSITORY, help="the sid checkout with the tokens")
    return parser.parse_args(given)


def runs(paths: list[Path]) -> list[dict]:
    """The summary of every scored run the paths name."""
    kept = []
    for path in paths:
        path = path.expanduser()
        files = sorted(path.rglob("results.json")) if path.is_dir() else [path]
        if not files or not files[0].is_file():
            raise SystemExit(f"No results.json at {path}.")
        for file in files:
            run = json.loads(file.read_text(encoding="utf-8"))
            if run.get("score") is None:
                print(f"{file}: no scored task, left out.")
                continue
            when = date.fromtimestamp(file.stat().st_mtime).isoformat()
            kept.append({"name": file.parent.name, "when": when, **{key: run[key] for key in SUMMARY if key in run}})
    return kept


def artboard(data: dict, crate: Path, fonts: dict[str, str]) -> str:
    """The whole artboard as one string."""
    read = lambda path: (HERE / path).read_text(encoding="utf-8")
    faces = "".join(
        f"@font-face {{ font-family: 'Figtree'; font-weight: {weight}; font-display: swap; src: url({address}); }}\n"
        for weight, address in sorted(fonts.items())
    )
    # `<` is written as an escape, so that no string in the data can end the script it stands in.
    embedded = json.dumps(data, ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c")
    text = read("design/Main.dc.html")
    for mark, value in {
        "/*{{FONTS}}*/": faces,
        "/*{{TOKENS}}*/": tokens.rules(crate),
        "/*{{STYLE}}*/": read("design/style.css"),
        "/*{{DATA}}*/null": embedded,
        "/*{{SCRIPT}}*/": "".join(read(name) for name in ("model.js", "design/i18n.js", "design/row.js", "design/logic.js")),
    }.items():
        text = text.replace(mark, value)
    return text


def index() -> dict:
    """The canvas's index: one interactive page that fills its window."""
    return {
        "v": 3,
        "createdOnFiles": {"v": 1, "at": datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")},
        "title": TITLE,
        "launch": {"view": "focused", "file": "Main.dc.html"},
        "pages": [],
        "boards": {"Main.dc.html": {"x": 0, "y": 0, **SIZE, "expand": "fill", "is_interactive": True, "title": "Leaderboard"}},
        "order": ["Main.dc.html"],
        "notes": {},
        "designSystems": [],
    }


def main(asked: argparse.Namespace) -> int:
    crate = asked.sid.expanduser() / "crates/design-tokens"
    if not (crate / "src/themes.rs").is_file():
        raise SystemExit(f"The design tokens are not at {crate}. Name the sid checkout with --sid.")
    data = {**boards.load(), "runs": runs(asked.results)}
    project = asked.out.expanduser().resolve() / "project"
    project.mkdir(parents=True, exist_ok=True)
    fonts = json.loads(asked.fonts.read_text(encoding="utf-8"))
    (project / "Main.dc.html").write_text(artboard(data, crate, fonts), encoding="utf-8", newline="\n")
    (project / "canvas.json").write_text(json.dumps(index(), indent=2), encoding="utf-8", newline="\n")
    rows = sum(len(board["rows"]) for board in data["boards"])
    print(f"{project}: {len(data['boards'])} boards, {rows} published rows, {len(data['runs'])} Sid run(s).")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(arguments()))
