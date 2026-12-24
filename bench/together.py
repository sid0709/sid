#!/usr/bin/env python3
"""Has one Sid window carry several tasks at once, a tab and an agent for each, then has them judged.

    python bench/together.py --root <data folder> --at-once 10 odysseys:<id>,<id> browsecomp:<id>,...

A run folder is made for each benchmark, as the site's own runs are. OPENROUTER_API_KEY pays for the judges; without
one in the environment it is read from Sid's Settings."""

from __future__ import annotations

import argparse
import datetime
import json
import math
import os
import shutil
import subprocess
import sys
import tempfile
from datetime import date
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE / "leaderboard"), str(HERE)]

import bu_bench  # noqa: E402
import catalog  # noqa: E402
import fixes  # noqa: E402
import keys  # noqa: E402
import sid_runner  # noqa: E402
from suites import SUITES  # noqa: E402

DRIVING = "~deepseek/deepseek-flash-latest"


def prepared(root: Path, asked: list[str], at_once: int) -> list[dict]:
    """The run folders and, of each task, what Sid is asked and where its outcome goes."""
    stamp = datetime.datetime.now()
    wanted = []
    for one in asked:
        name, _, ids = one.partition(":")
        suite = catalog.BY_ID[name]
        load, _ = SUITES[name]
        tasks, _ = load(catalog.data_folder(suite, root))
        run = f"{stamp:%Y%m%d-%H%M%S}-{name}"
        out = root / "runs" / run
        day = fixes.asof(out, date.today())
        chosen = bu_bench.chosen([fixes.adjusted(name, task, day) for task in tasks], ids.split(","), None)
        settings = {"ids": ids.split(","), "tasks": len(chosen), "parallel": min(at_once, len(chosen)),
                    "driving": DRIVING, "judge": suite.model, "one_window": True}
        bu_bench.write(out / "run.json", {"id": run, "suite": name, "board": suite.board, "name": suite.name,
                                          "started": stamp.isoformat(timespec="seconds"), "settings": settings, "state": "running"})
        for task in chosen:
            folder = out / task["task_id"]
            (folder / "runs").mkdir(parents=True, exist_ok=True)
            wanted.append({"out": out, "suite": suite, "task": task, "folder": folder})
    return wanted


def carry(sid: Path, wanted: list[dict], at_once: int, log: Path) -> None:
    """One Sid for all of them. What it wrote and recorded is moved into each task's folder before the profile goes."""
    data = Path(tempfile.mkdtemp(prefix="sid-bench-"))
    try:
        (data / "agent.json").write_text(json.dumps({"driving": DRIVING, "decides": True, "thinking": True}), encoding="utf-8")
        asked = [{"task": one["task"]["confirmed_task"], "out": str(one["folder"] / "runs/sid-outcome.json"),
                  "minutes": bu_bench.MINUTES} for one in wanted]
        task_file = log / "sid-tasks.json"
        task_file.write_text(json.dumps({"at_once": at_once, "tasks": asked}), encoding="utf-8")
        env = {name: value for name, value in os.environ.items() if name.upper() in sid_runner.PASSED}
        env.update(SID_AUTOMATION="1", SID_DATA_DIR=str(data), SID_BENCH_TASK=str(task_file))
        limit = bu_bench.MINUTES * 60 * math.ceil(len(wanted) / at_once) + sid_runner.GRACE_SECONDS
        with open(log / "sid.log", "ab") as said:
            process = subprocess.Popen([str(sid), sid_runner.START], env=env, stdin=subprocess.DEVNULL, stdout=said, stderr=said)
            try:
                process.wait(limit)
            except subprocess.TimeoutExpired:
                sid_runner.stop_tree(process)
        sid_runner.keep_diagnostics(data, log)
        for one in wanted:
            kept(data, one)
    finally:
        try:
            sid_runner.clear(data)
        except OSError as error:
            print(f"the profile could not be removed: {error}", file=sys.stderr)


def kept(data: Path, one: dict) -> None:
    """One task's outcome, records and files, where a run of its own would have left them. A task Sid told nothing of has
    none, and is not judged."""
    folder = one["folder"]
    try:
        outcome = json.loads((folder / "runs/sid-outcome.json").read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return
    if made := outcome.get("folder"):
        to = folder / "runs" / Path(made).name
        if Path(made).is_dir() and not to.exists():
            shutil.move(made, to)
            outcome["folder"] = str(to)
    chat = outcome.pop("chat", None)
    if chat and (data / "agent-chats" / chat).is_dir():
        shutil.copytree(data / "agent-chats" / chat, folder / "runs/files", dirs_exist_ok=True)
        outcome["files"] = str(folder / "runs/files")
    bu_bench.write(folder / "outcome.json", {**outcome, "hung": False, "restarts": 0})
    bu_bench.write(folder / "asked.json", {"adjusted": one["task"].get("adjusted", [])})


def main(asked: argparse.Namespace) -> int:
    root = asked.root.resolve()
    sid = sid_runner.find_sid()
    if not sid or not sid_runner.has_bench_mode(sid):
        raise SystemExit("No built Sid with bench mode.")
    keys.Keys(root / "keys.env", os.environ, keys.sid_keys_file(os.environ)).load()
    if not os.environ.get("OPENROUTER_API_KEY"):
        raise SystemExit("OPENROUTER_API_KEY is not set.")
    wanted = prepared(root, asked.suites, asked.at_once)
    outs = sorted({one["out"] for one in wanted})
    for out in outs:
        print(out.name, flush=True)
    carry(sid, wanted, asked.at_once, outs[0])
    for out in outs:
        ran = [one for one in wanted if one["out"] == out and (one["folder"] / "outcome.json").is_file()]
        run = bu_bench.read(out / "run.json")
        code = 1
        if ran:
            settings = {**run["settings"], "ids": [one["task"]["task_id"] for one in ran], "parallel": 4}
            with open(out / "log.txt", "ab") as log:
                code = subprocess.run(catalog.command(ran[0]["suite"], root, out, settings), stdout=log, stderr=log).returncode
        bu_bench.write(out / "run.json", {**run, "state": "done" if code == 0 else "failed"})
        told = bu_bench.read(out / "results.json") or {"results": []}
        for result in told["results"]:
            print(out.name, result["task_id"][:10], result.get("score"), result.get("cut"), round(result.get("seconds", 0)),
                  result.get("cost"), result.get("error", "")[:80], flush=True)
    return 0


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--at-once", type=int, default=10)
    parser.add_argument("suites", nargs="+")
    raise SystemExit(main(parser.parse_args()))
