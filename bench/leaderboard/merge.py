"""Puts what a later run found of some tasks in the place of an earlier run's, so that both are one record.

    python bench/leaderboard/merge.py <run folder to add to> <run folder to take from> <why, in English> <why, in Korean>

Each task taken over is marked as run again, with why: a score made of a first try for some tasks and a later one for others
is not what one run would give, and the page says so. What the tasks held before, and the run they were taken from, are kept
under `removed`, beside the folder of the runs."""

from __future__ import annotations

import shutil
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]

import bu_bench  # noqa: E402


def merged(into: dict, later: dict) -> dict:
    """The earlier run's results with the later one's in their tasks' places, and its numbers counted again."""
    taken = {one["task_id"]: one for one in later["results"]}
    results = [taken.pop(one["task_id"], one) for one in into["results"]] + list(taken.values())
    counted = bu_bench.summary(results)
    return {**into, **counted, "tasks": max(into["tasks"], len(results)), "results": results}


def rulings(into: dict, later: dict, names: list[str], why: dict) -> dict:
    """What was ruled of the tasks taken over spoke of the answer they had then: the later run's rulings take its place."""
    return {**{name: one for name, one in into.items() if name not in names},
            **{name: {**later.get(name, {}), "rerun": why} for name in names}}


def moved(outcome: Path, later: Path, into: Path) -> None:
    """An outcome says where its run's records are: they are where it is now."""
    said = bu_bench.read(outcome)
    for key in ("folder", "files"):
        if said and said.get(key) and Path(said[key]).is_relative_to(later.resolve()):
            said[key] = str(into.resolve() / Path(said[key]).relative_to(later.resolve()))
    if said:
        bu_bench.write(outcome, said)


def main(into: Path, later: Path, why: dict) -> int:
    runs = [bu_bench.read(folder / "run.json") for folder in (into, later)]
    if not all(runs) or any(run["state"] == "running" for run in runs) or runs[0]["suite"] != runs[1]["suite"]:
        print("Two ended runs of one benchmark are merged.")
        return 1
    found = bu_bench.read(later / "results.json")
    names = [one["task_id"] for one in found["results"]]
    away = into.parent.parent / "removed"
    before = away / f"{into.name}-before-{later.name}"
    before.mkdir(parents=True)
    for kept in ("results.json", "review.json"):
        if (into / kept).exists():
            shutil.copy2(into / kept, before / kept)
    for name in names:
        if (into / name).exists():
            shutil.move(into / name, before / name)
        shutil.copytree(later / name, into / name)
        moved(into / name / "outcome.json", later, into)
    review = rulings(bu_bench.read(into / "review.json") or {}, bu_bench.read(later / "review.json") or {}, names, why)
    bu_bench.write(into / "results.json", merged(bu_bench.read(into / "results.json"), found))
    bu_bench.write(into / "review.json", review)
    shutil.move(later, away / later.name)
    print(f"{len(names)} tasks of {later.name} are in {into.name} now: {', '.join(names)}.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(Path(sys.argv[1]), Path(sys.argv[2]), {"en": sys.argv[3], "ko": sys.argv[4]}))
