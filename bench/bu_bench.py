#!/usr/bin/env python3
"""Carries out the tasks of BU Bench V2.1 with the Sid app and has the benchmark's own judge score them.

The benchmark is not a part of this repository. Its tasks, judge and scoring are used as they are (`evaluation.py` in a
clone of https://github.com/browser-use/benchmark, installed with `uv sync`); this file carries each task out with Sid
(`sid_runner.py` beside it) and writes down for the judge what the run saw and did (`evidence.py`).

    python packaging/build.py
    uv run --project ../benchmark python bench/bu_bench.py --benchmark ../benchmark --out ~/sid-bench/first

OPENROUTER_API_KEY, read from the environment, pays for the runs and for the judge. With OPENAI_API_KEY there as well, the judge
is asked at its maker's (GOOGLE_API_KEY for `--set Stealth_Bench_V1`, the benchmark's bot-protection tasks).
A task that was carried out or scored before is not paid for again: the same command goes on where it stopped. `--check`
says whether everything is in place and pays nothing. The web app in `web/` starts these runs from its page.

The benchmark keeps its tasks encrypted, out of crawlers and training data. What this writes holds their plain text, so
`--out` may not lie in a repository.

The published scores were made with the benchmark's cloud browsers. Here it is Sid on this computer, as a new profile
has it: its CAPTCHA skills are off, but the agent may still tick a page's "verify you are human" box, as it did on the
first runs. A site that turns it away costs points: compare Sid with Sid first.
"""

from __future__ import annotations

import argparse
import asyncio
import collections
import importlib
import json
import os
import statistics
import subprocess
import sys
import time
from pathlib import Path

import evidence
import sid_runner

HERE = Path(__file__).resolve().parent
REPOSITORY = HERE.parent
BENCHMARK = "BU_Bench_V2"
# The key each set's judge is paid with, when it is there. Without it the judge is asked through OpenRouter, with the key of
# the runs: the findings judge is the same model there. Gemini 2.5 Flash is served there no more (looked up 2026-12-23), so
# the other set, whose scores take no rank on the page, has the judge of the page's other suites.
JUDGE_KEYS = {BENCHMARK: "OPENAI_API_KEY", "Stealth_Bench_V1": "GOOGLE_API_KEY"}
SERVED = {BENCHMARK: "openai/gpt-5.6-luna", "Stealth_Bench_V1": "openai/gpt-6-luna"}
OPENROUTER = "https://openrouter.ai/api/v1"
RUNNER = HERE / "sid_runner.py"
# The time the benchmark gives a task. A run is told of it by the runner; one that does not come back is stopped here.
MINUTES = 60
GRACE_SECONDS = 180


def arguments(given: list[str] | None = None) -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--benchmark", type=Path, required=True, help="the clone of the benchmark")
    parser.add_argument("--out", type=Path, required=True, help="where the runs and scores go, outside every repository")
    parser.add_argument("--tasks", type=int, help="this many tasks, spread evenly over the set; all of them without it")
    parser.add_argument("--ids", nargs="+", help="these tasks only")
    parser.add_argument("--parallel", type=int, default=1, help="how many tasks run at once, each with a Sid of its own")
    parser.add_argument("--driving", default="~deepseek/deepseek-flash-latest", help="the model that drives, as OpenRouter names it")
    parser.add_argument("--runner", type=Path, default=RUNNER)
    parser.add_argument("--set", default=BENCHMARK, choices=sorted(JUDGE_KEYS), help="which of the benchmark's task sets")
    parser.add_argument("--no-judge", action="store_true", help="carry the tasks out and leave them unscored")
    parser.add_argument("--check", action="store_true", help="only say whether everything is in place")
    return parser.parse_args(given)


def chosen(tasks: list[dict], ids: list[str] | None, count: int | None) -> list[dict]:
    """The tasks asked for: these ids, else `count` of them spread evenly over the set, else all."""
    if ids:
        by_id = {task["task_id"]: task for task in tasks}
        unknown = [name for name in ids if name not in by_id]
        if unknown:
            raise SystemExit(f"The benchmark has no task {', '.join(unknown)}.")
        return [by_id[name] for name in ids]
    if count is None or count >= len(tasks):
        return tasks
    return [tasks[index * len(tasks) // count] for index in range(count)]


def missing(asked: argparse.Namespace) -> list[str]:
    """What has to be put in place first, in words."""
    needs = []
    if not asked.runner.is_file():
        needs.append(f"There is no runner at {asked.runner}.")
    elif asked.runner == RUNNER and not ((sid := sid_runner.find_sid()) and sid_runner.has_bench_mode(sid)):
        needs.append("No Sid with bench mode is built: python packaging/build.py (or name one with SID_EXE).")
    if not os.environ.get("OPENROUTER_API_KEY"):
        needs.append("OPENROUTER_API_KEY is not set: the runs are paid with it.")
    out = asked.out.expanduser().resolve()
    if in_repository(out):
        needs.append(f"{out} lies in a repository, and the benchmark asks not to publish its tasks.")
    return needs


def judge_of(evaluation, task_set: str):
    """The benchmark's own judge, or the one OpenRouter serves in its place (`SERVED`)."""
    if os.environ.get(JUDGE_KEYS[task_set]):
        return evaluation.create_judge(task_set)
    # The findings judge's client, with its settings, speaks to any server of that API.
    os.environ["OPENAI_API_KEY"] = os.environ["OPENROUTER_API_KEY"]
    judge = evaluation.create_judge(BENCHMARK, SERVED[task_set])
    judge.base_url = OPENROUTER
    return judge


def in_repository(folder: Path) -> bool:
    return any((above / ".git").exists() for above in [folder, *folder.parents])


def read(path: Path) -> dict | None:
    return json.loads(path.read_text(encoding="utf-8")) if path.exists() else None


def write(path: Path, value: dict) -> None:
    """Written beside and moved over, so that a stop in the middle leaves no half of it."""
    path.parent.mkdir(parents=True, exist_ok=True)
    beside = path.with_suffix(".writing")
    beside.write_text(json.dumps(value, indent=2, ensure_ascii=False), encoding="utf-8")
    for attempt in range(40):
        try:
            beside.replace(path)
            return
        except PermissionError:  # Windows replaces no file that another has open, such as one the page is reading.
            if attempt == 39:
                raise
            time.sleep(0.05)


async def carry_out(task: dict, folder: Path, asked: argparse.Namespace) -> dict:
    """Has the runner do the task, and gives what it says of it (`run::Outcome`)."""
    runs = folder / "runs"
    runs.mkdir(parents=True, exist_ok=True)
    wanted = {"task": task["confirmed_task"], "runs": str(runs), "driving": asked.driving, "minutes": MINUTES}
    # The judge's key, and the one that downloads data, are none of the run's business.
    withheld = (*JUDGE_KEYS.values(), "HF_TOKEN")
    environment = {name: value for name, value in os.environ.items() if name not in withheld}
    with open(folder / "runner.log", "ab") as log:
        command = [sys.executable, str(asked.runner)] if asked.runner.suffix == ".py" else [str(asked.runner)]
        process = await asyncio.create_subprocess_exec(
            *command, stdin=asyncio.subprocess.PIPE, stdout=asyncio.subprocess.PIPE, stderr=log, env=environment
        )
        try:
            said, _ = await asyncio.wait_for(process.communicate(json.dumps(wanted).encode()), MINUTES * 60 + GRACE_SECONDS)
        except asyncio.TimeoutError:
            process.kill()
            await process.wait()
            raise RuntimeError("the runner did not come back") from None
    if process.returncode:
        raise RuntimeError(f"the runner failed: see {folder / 'runner.log'}")
    outcome = json.loads(said)
    # A run that never came to a page (no credit left, a key refused, a Sid that hung) says nothing of how Sid does the
    # task: it is no zero, and is left to be done again.
    if not outcome["done"] and not any(evidence.entries(leg) for leg in evidence.legs(outcome)):
        why = "Sid's main thread stopped responding" if outcome.get("hung") else outcome["answer"]
        raise RuntimeError(f"the run never saw a page: {why}")
    write(folder / "outcome.json", outcome)
    # What this run was asked, when that is not the benchmark's own wording (`fixes.py`).
    write(folder / "asked.json", {"adjusted": task.get("adjusted", [])})
    return outcome


async def one(task: dict, asked: argparse.Namespace, evaluation, judge, gate: asyncio.Semaphore) -> dict:
    """Carries one task out and has it scored, each only when it was not before."""
    name = task["task_id"]
    folder = asked.out / name
    result = {"task_id": name}
    try:
        async with gate:
            outcome = read(folder / "outcome.json") or await carry_out(task, folder, asked)
        trace = evidence.trace(task["confirmed_task"], outcome)
        result.update({key: outcome[key] for key in ("done", "cut", "seconds")}, cost=spent(outcome), steps=len(trace["agent_steps"]))
        if outcome.get("restarts"):
            result["restarts"] = outcome["restarts"]
        if changes := (read(folder / "asked.json") or {}).get("adjusted"):
            result["adjusted"] = changes
        if judge is not None:
            score = read(folder / "score.json")
            if score is None:
                score = await evaluation.judge_trace(task, trace, judge, getattr(asked, "set", BENCHMARK), artifact_dir=folder / "judge")
                write(folder / "score.json", score)
            result["score"] = score["score"]
    except Exception as error:  # One task's failure is told of and leaves the others alone.
        result["error"] = f"{type(error).__name__}: {error}"
    print(line(result), flush=True)
    return result


def spent(outcome: dict) -> float:
    """What the run cost. Sid says nothing of it when the time runs out on a run; the run's own record does."""
    record = read(Path(outcome.get("folder") or "none") / "spent.json") or {}
    return max(record.get("cost", 0.0), outcome["cost"], 0.0)


def line(result: dict) -> str:
    """One task, in one line."""
    if "error" in result:
        return f"{result['task_id']}  {result['error']}"
    score = f"{result['score'] * 100:5.1f}" if "score" in result else "    -"
    return f"{result['task_id']}  {score}  {result['seconds']:6.0f} s  ${result['cost']:.4f}  {result['steps']:3} steps  {result['cut']}".rstrip()


def summary(results: list[dict]) -> dict:
    """The set in numbers. A task with no score is not a zero: it is counted apart. So is one cut because it was handed to
    a person and nobody came (`cut` is `hands`): a run with no person says nothing of how it goes with one."""
    ran = [result for result in results if "cost" in result]
    scores = [result["score"] for result in ran if "score" in result and result.get("cut") != "hands"]
    return {
        "tasks": len(results),
        "carried_out": len(ran),
        "scored": len(scores),
        "adjusted": sum("adjusted" in result for result in results),
        "score": round(100 * statistics.mean(scores), 1) if scores else None,
        "whole": sum(score == 1 for score in scores),
        "cut": dict(collections.Counter(result["cut"] for result in ran if result["cut"])),
        "cost": round(sum(result["cost"] for result in ran), 4),
        "cost_per_task": round(statistics.mean(result["cost"] for result in ran), 4) if ran else None,
        "median_seconds": round(statistics.median(result["seconds"] for result in ran), 1) if ran else None,
    }


def commit(folder: Path) -> str:
    """Which commit a checkout is at, marked when files in it were changed."""
    asked = subprocess.run(["git", "-C", str(folder), "describe", "--always", "--dirty", "--exclude=*"], capture_output=True, text=True)
    return asked.stdout.strip()


async def score_all(tasks: list[dict], asked: argparse.Namespace, evaluation, judge, told: dict) -> list[dict]:
    """Carries out and scores the tasks, a few at a time, and keeps `results.json` with those that have ended."""
    gate = asyncio.Semaphore(asked.parallel)
    ended: dict[int, dict] = {}

    async def kept(at: int, task: dict) -> None:
        ended[at] = await one(task, asked, evaluation, judge, gate)
        results = [ended[key] for key in sorted(ended)]
        write(asked.out / "results.json", {**told, **summary(results), "tasks": len(tasks), "results": results})

    await asyncio.gather(*(kept(at, task) for at, task in enumerate(tasks)))
    return [ended[key] for key in sorted(ended)]


async def main(asked: argparse.Namespace) -> int:
    asked.out, asked.benchmark = asked.out.expanduser().resolve(), asked.benchmark.expanduser().resolve()
    sys.path.insert(0, str(asked.benchmark))
    evaluation = importlib.import_module("evaluation")
    every = evaluation.load_tasks(asked.set)
    tasks = chosen(every, asked.ids, asked.tasks)
    needs = missing(asked)
    print(f"{len(tasks)} tasks, driven by {asked.driving}, {asked.parallel} at once")
    if needs or asked.check:
        print("\n".join(needs) or "Everything is in place.")
        return 1 if needs else 0
    judge = None if asked.no_judge else judge_of(evaluation, asked.set)
    told = {"driving": asked.driving, "app": sid_runner.version(), "harness": commit(REPOSITORY),
            "benchmark": commit(asked.benchmark), "total": len(every)}
    results = await score_all(tasks, asked, evaluation, judge, told)
    print(json.dumps({**told, **summary(results)}, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(asyncio.run(main(arguments())))
