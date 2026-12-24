#!/usr/bin/env python3
"""Carries out the tasks of one open-data benchmark with the Sid app and scores them, as `bu_bench.py` does for BU Bench.

    python bench/leaderboard/suite_run.py --suite webvoyager --data <folder> --out <folder> --tasks 5

OPENROUTER_API_KEY pays for the runs and for the judge. A task carried out or scored before is not paid for again. What
is written holds the tasks' plain text, so `--out` may not lie in a repository."""

from __future__ import annotations

import argparse
import asyncio
import json
import os
import sys
from datetime import date
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]

import bu_bench  # noqa: E402
import fixes  # noqa: E402
import judging  # noqa: E402
import sid_runner  # noqa: E402
from suites import SUITES  # noqa: E402


def arguments(given: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--suite", required=True, choices=sorted(SUITES))
    parser.add_argument("--data", type=Path, required=True, help="the folder the benchmark's data was downloaded to")
    parser.add_argument("--out", type=Path, required=True, help="where the runs and scores go, outside every repository")
    parser.add_argument("--tasks", type=int, help="this many tasks, spread evenly over the set; all of them without it")
    parser.add_argument("--ids", nargs="+", help="these tasks only")
    parser.add_argument("--parallel", type=int, default=1)
    parser.add_argument("--driving", default="~deepseek/deepseek-flash-latest")
    parser.add_argument("--judge-model", default="openai/gpt-6-luna")
    parser.add_argument("--runner", type=Path, default=bu_bench.RUNNER)
    return parser.parse_args(given)


class Judge:
    """A suite's judge in the shape `bu_bench.one` calls the benchmark's own module."""

    def __init__(self, judge, tasks: list[dict], data: Path, model: str, ask=judging.ask):
        self.judge, self.data, self.model, self.ask = judge, data, model, ask
        self.tasks = {task["task_id"]: task for task in tasks}

    async def judge_trace(self, task, trace, llm, benchmark, *, artifact_dir: Path):
        return await asyncio.to_thread(self.judge, task, trace, artifact_dir.parent, self.data, self.model, self.ask)


async def main(asked: argparse.Namespace) -> int:
    asked.out, asked.data = asked.out.expanduser().resolve(), asked.data.expanduser().resolve()
    if bu_bench.in_repository(asked.out):
        print(f"{asked.out} lies in a repository, and a benchmark's tasks are not to be published.")
        return 1
    load, judge = SUITES[asked.suite]
    tasks, total = load(asked.data)
    day = fixes.asof(asked.out, date.today())
    tasks = [fixes.adjusted(asked.suite, task, day) for task in tasks]
    chosen = bu_bench.chosen(tasks, asked.ids, asked.tasks)
    print(f"{len(chosen)} tasks, driven by {asked.driving}, {asked.parallel} at once", flush=True)
    told = {"driving": asked.driving, "app": sid_runner.version(), "harness": bu_bench.commit(bu_bench.REPOSITORY),
            "total": total, "judge": asked.judge_model}
    shim = Judge(judge, chosen, asked.data, asked.judge_model)
    results = await bu_bench.score_all(chosen, asked, shim, asked.judge_model, told)
    print(json.dumps({**told, **bu_bench.summary(results)}, indent=2))
    return 0


if __name__ == "__main__":
    if not os.environ.get("OPENROUTER_API_KEY"):
        raise SystemExit("OPENROUTER_API_KEY is not set.")
    raise SystemExit(asyncio.run(main(arguments())))
