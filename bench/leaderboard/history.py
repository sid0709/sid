#!/usr/bin/env python3
"""Writes what was tested, run by run, into the repository (`bench/history`).

    python bench/leaderboard/history.py <data folder>/runs

The repository is public and a benchmark's tasks are not to be published, so a record holds each task's id, verdict,
ruling, cost and time, and nothing of what was asked, answered or seen: that stays in the data folder."""

from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]

import bu_bench  # noqa: E402
import runs  # noqa: E402

HISTORY = HERE.parent / "history"
# Only what is named here is written: a field added to a result is left out until someone names it.
RUN = ("id", "suite", "name", "started", "state")
ASKED = ("tasks", "parallel", "driving", "judge")
MADE = ("driving", "app", "harness", "judge", "total")
TASK = ("task_id", "score", "judged", "corrected", "ignored", "why", "rerun", "done", "cut", "seconds", "cost", "steps", "restarts")


def only(source: dict, names: tuple[str, ...]) -> dict:
    return {name: source[name] for name in names if name in source}


def record(folder: Path) -> dict | None:
    """One run as it is kept, with the rulings applied. None for a folder that holds no run."""
    run = runs.read(folder / "run.json")
    if not run.get("id"):
        return None
    told = runs.read(folder / "results.json")
    results = runs.reviewed(told.get("results", []), runs.read(folder / "review.json"))
    totals = bu_bench.summary(results)
    del totals["tasks"]
    kept = []
    for result in results:
        task = only(result, TASK)
        if "adjusted" in result:
            task["reworded"] = True
        # An error's words may hold paths of the PC, or the page's own: its kind alone is kept.
        if "error" in result:
            task["error"] = result["error"].split(":")[0]
        kept.append(task)
    return {**only(run, RUN), "asked": only(run.get("settings", {}), ASKED), **only(told, MADE),
            "ended": len(kept), **totals, "results": kept}


def main(source: Path, target: Path = HISTORY) -> int:
    target.mkdir(parents=True, exist_ok=True)
    written = 0
    for folder in sorted(path for path in source.iterdir() if path.is_dir()):
        if kept := record(folder):
            text = json.dumps(kept, indent=1, ensure_ascii=False) + "\n"
            (target / f"{kept['id']}.json").write_text(text, encoding="utf-8", newline="\n")
            written += 1
    print(f"{written} runs written to {target}")
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    raise SystemExit(main(Path(sys.argv[1])))
