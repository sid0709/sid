"""Adds tasks to a run that has ended, so that they are scored as one with those it had.

    python bench/leaderboard/extend.py <data folder of the benchmark> <run folder> <how many>

The new tasks are spread evenly over those the run does not have. Only the run's list of tasks is written; go on with it
from the page ("Continue"), which carries out what has no result yet and keeps the rest."""

from __future__ import annotations

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]

import bu_bench  # noqa: E402
from suites import SUITES  # noqa: E402


def extended(every: list[str], had: list[str], count: int) -> list[str]:
    """The tasks the run is to hold: those it had, in their order, then `count` it had not."""
    others = [{"task_id": name} for name in every if name not in set(had)]
    return had + [task["task_id"] for task in bu_bench.chosen(others, None, count)]


def main(data: Path, folder: Path, count: int) -> int:
    run = bu_bench.read(folder / "run.json")
    if not run or run["state"] == "running":
        print("There is no ended run there.")
        return 1
    results = bu_bench.read(folder / "results.json")
    # A task that errored goes after those that are done, so that going on shows them at once.
    had = [one["task_id"] for one in sorted(results["results"], key=lambda one: "error" in one)]
    tasks, _ = SUITES[run["suite"]][0](data)
    ids = extended([task["task_id"] for task in tasks], had, count)
    bu_bench.write(folder / "results.before-extending.json", results)
    # Stopped, so that the page offers to go on with it.
    bu_bench.write(folder / "run.json", {**run, "state": "stopped", "settings": {**run["settings"], "ids": ids, "tasks": len(ids)}})
    print(f"{len(had)} tasks had, {len(ids) - len(had)} added, {len(ids)} in all.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3])))
