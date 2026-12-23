#!/usr/bin/env python3
"""Reads the agent's run folders and prints how the runs went: how they ended, how long the models, the looks at the
page and the actions on it took, how much of each prompt the provider served from its cache, and how many looks had no
picture. It is the measure of the Full Agent plan (docs/full-agent-harness.md): run it before and after a change, on
the runs of each.

It prints numbers only: never a request, an address, a title or anything a page said.

    python3 packaging/agent_runs.py                    every run in Sid's data folder
    python3 packaging/agent_runs.py --since 20261211   the runs that began on or after that day
    python3 packaging/agent_runs.py --since 20261214-0800   or on or after that moment (a run's folder is named by
                                                       its local time), to part the runs of one day by a build
    python3 packaging/agent_runs.py --runs <folder>    another folder of runs (SID_DATA_DIR/runs, say)
"""
from __future__ import annotations

import argparse
import json
import os
import re
import statistics
import sys
from dataclasses import dataclass, field
from datetime import datetime
from pathlib import Path
from typing import Dict, List, Optional

#: What a look that had no picture says (crates/desktop/src/sidebar/agent/browser.rs), in that step's own trace
#: (`N.json`). The model's prompt of a later step (`N.model.json`) holds it again in its history.
MAP_ONLY = "could only provide the page map"
MODEL_FILE = re.compile(r"^(\d+)\.model\.json$")
STEP_FILE = re.compile(r"^(\d+)\.json$")
LOOK_FILE = re.compile(r"^(\d+)\.page\.txt$")
#: What the harness did in the leg, a record to a line, with how long it took (sid-harness, conduct/diagnostics.rs).
DIAGNOSTICS = "diagnostics.jsonl"


@dataclass
class Leg:
    """One run of the harness: a folder under a run's folder. The parts of a task that work side by side have one each."""
    run: str
    model: str = ""
    steps: int = 0
    finished: Optional[bool] = None
    last_status: str = ""
    wall: Optional[float] = None
    driving: List[float] = field(default_factory=list)
    decisions: List[float] = field(default_factory=list)
    input_tokens: int = 0
    cached_tokens: int = 0
    cache_written: int = 0
    history_over_budget: int = 0
    looks: int = 0
    map_only: int = 0
    skills: int = 0
    look_ms: List[float] = field(default_factory=list)
    action_ms: List[float] = field(default_factory=list)


def read_json(path: Path):
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return None


def moment(text) -> Optional[datetime]:
    if not isinstance(text, str):
        return None
    try:
        return datetime.fromisoformat(text.replace("Z", "+00:00"))
    except ValueError:
        return None


def read_times(path: Path, leg: Leg) -> None:
    """How long each look at the page that came back took, and each batch of actions that asked for any."""
    try:
        lines = path.read_text(encoding="utf-8", errors="ignore").splitlines()
    except OSError:
        return
    for line in lines:
        try:
            record = json.loads(line)
        except ValueError:
            continue  # the last line of a run that was cut off
        if not isinstance(record, dict) or not isinstance(record.get("elapsedMs"), (int, float)):
            continue
        if record.get("phase") == "observe.attempt" and record.get("ok"):
            leg.look_ms.append(record["elapsedMs"])
        elif record.get("phase") == "actions" and record.get("requested"):
            leg.action_ms.append(record["elapsedMs"])


def read_leg(run: str, folder: Path) -> Leg:
    leg = Leg(run=run)
    state = read_json(folder / "state.json") or {}
    session = read_json(folder / "session.json") or {}
    leg.model = str(session.get("model") or "")
    leg.steps = int(state.get("step") or 0)
    leg.finished = state.get("finished")
    leg.last_status = str(state.get("lastStatus") or "")
    started, saved = moment(session.get("started")), moment(state.get("savedAt"))
    if started and saved:
        leg.wall = (saved - started).total_seconds()
    usage = state.get("usage") or {}
    leg.input_tokens = int(usage.get("inputTokens") or 0)
    leg.cached_tokens = int(usage.get("cachedTokens") or 0)
    leg.cache_written = int(usage.get("cacheWriteTokens") or 0)
    leg.skills = len((state.get("task") or {}).get("skills") or [])
    read_times(folder / DIAGNOSTICS, leg)
    for path in folder.iterdir():
        if MODEL_FILE.match(path.name):
            for call in read_json(path) or []:
                if not isinstance(call, dict) or not isinstance(call.get("latencyMs"), (int, float)):
                    continue
                if call.get("kind") == "decision":
                    leg.decisions.append(call["latencyMs"] / 1000)
                    continue
                leg.driving.append(call["latencyMs"] / 1000)
                used, budget = call.get("historyTokens"), call.get("historyBudget")
                if isinstance(used, int) and isinstance(budget, int) and used > budget:
                    leg.history_over_budget += 1
        elif LOOK_FILE.match(path.name):
            leg.looks += 1
        elif STEP_FILE.match(path.name):
            try:
                if MAP_ONLY in path.read_text(encoding="utf-8", errors="ignore"):
                    leg.map_only += 1
            except OSError:
                pass
    return leg


def read_legs(runs: Path, since: str = "") -> List[Leg]:
    legs = []
    for run in sorted(os.listdir(runs)) if runs.is_dir() else []:
        if run < since or not (runs / run).is_dir():
            continue
        for leg in sorted((runs / run).iterdir()):
            # A run whose chat has no folder keeps its files beside its legs: they are none.
            if (leg / "session.json").is_file():
                legs.append(read_leg(run, leg))
    return legs


#: How a run ended, as its folder's ending.json says (sid-harness, record/ending), in the order the summary lists
#: them. `running` is a run going on now; `waiting`, one waiting for the person; `stalled`, one that has not moved
#: for five minutes while it did not wait. After the fact, each of the three is a run cut off when Sid quit or crashed.
CAUSES = ["answered", "stopped", "failed", "crashed", "running", "waiting", "stalled", "ended"]


def read_endings(runs: Path, since: str = "") -> Dict[str, int]:
    """How the runs ended, counted by cause; `not recorded` for the runs from before Sid kept it (1.27.7)."""
    counts: Dict[str, int] = {}
    for run in sorted(os.listdir(runs)) if runs.is_dir() else []:
        if run < since or not (runs / run).is_dir():
            continue
        ending = read_json(runs / run / "ending.json") or {}
        cause = ending.get("cause") if isinstance(ending, dict) else None
        cause = cause if cause in CAUSES else "not recorded"
        counts[cause] = counts.get(cause, 0) + 1
    return counts


def ending_line(counts: Dict[str, int]) -> str:
    named = [f"{counts[cause]} {cause}" for cause in CAUSES + ["not recorded"] if counts.get(cause)]
    return "Runs by how they ended: " + (", ".join(named) if named else "none")


def median(values) -> Optional[float]:
    return statistics.median(values) if values else None


def percentile(values, share: float) -> Optional[float]:
    if not values:
        return None
    ordered = sorted(values)
    return ordered[min(len(ordered) - 1, int(len(ordered) * share))]


def seconds(value: Optional[float]) -> str:
    return "-" if value is None else f"{value:.1f} s"


def milliseconds(value: Optional[float]) -> str:
    return "-" if value is None else f"{value:,.0f} ms"


def share(part: float, whole: float) -> str:
    return "-" if not whole else f"{100 * part / whole:.0f}%"


def summary(legs: List[Leg]) -> List[str]:
    """The table of numbers, from these legs."""
    if not legs:
        return ["No run folders."]
    lines = []
    unfinished = [leg for leg in legs if leg.finished is False]
    lines.append(f"Legs: {len(legs)}; with no end the harness recorded (stopped, closed, quit or crashed): "
                 f"{len(unfinished)} ({share(len(unfinished), len(legs))})")
    models = sorted({leg.model for leg in legs if leg.driving})
    for model in models:
        calls = [value for leg in legs if leg.model == model for value in leg.driving]
        lines.append(f"Driving model {model}: {len(calls)} calls, median {seconds(median(calls))}, "
                     f"p90 {seconds(percentile(calls, 0.9))}")
    timed = [leg for leg in legs if leg.wall]
    lines.append(f"Wall time spent waiting on the driving model: "
                 f"{share(sum(sum(leg.driving) for leg in timed), sum(leg.wall for leg in timed))}")
    per_step = [leg.input_tokens / leg.steps for leg in legs if leg.steps and leg.input_tokens]
    if per_step:
        lines.append(f"Input tokens per step: median {median(per_step) / 1000:.0f}k, "
                     f"p90 {percentile(per_step, 0.9) / 1000:.0f}k")
    total = sum(leg.input_tokens for leg in legs)
    lines.append(f"Prompt cache, as a share of input tokens: {share(sum(leg.cached_tokens for leg in legs), total)} "
                 f"read, {share(sum(leg.cache_written for leg in legs), total)} written")
    over = sum(leg.history_over_budget for leg in legs)
    calls = sum(len(leg.driving) for leg in legs)
    lines.append(f"Driving calls with the history over its budget: {over} of {calls}")
    looks = sum(leg.looks for leg in legs)
    lines.append(f"Looks with no picture: {sum(leg.map_only for leg in legs)} of {looks}")
    decisions = [value for leg in legs for value in leg.decisions]
    lines.append(f"Decision-model checks: {len(decisions)}, median {seconds(median(decisions))}")
    for name, times in (("Looks at the page", [value for leg in legs for value in leg.look_ms]),
                        ("Batches of actions", [value for leg in legs for value in leg.action_ms])):
        lines.append(f"{name}: {len(times)}, median {milliseconds(median(times))}, "
                     f"p90 {milliseconds(percentile(times, 0.9))}")
    return lines


def rows(legs: List[Leg], count: int) -> List[str]:
    """One line for each of the last `count` legs."""
    lines = [f"{'run':22} {'model':22} {'steps':>5} {'end':>11} {'wall':>8} {'drive':>8} {'in/step':>7} "
             f"{'cached':>6} {'no picture':>10}"]
    for leg in legs[-count:]:
        if leg.finished:
            end = leg.last_status if leg.last_status not in ("", "working") else "ended"
        else:
            end = "no end" if leg.finished is False else "?"
        per_step = f"{leg.input_tokens / leg.steps / 1000:.0f}k" if leg.steps and leg.input_tokens else "-"
        lines.append(f"{leg.run:22} {leg.model[:22]:22} {leg.steps:>5} {end[:11]:>11} {seconds(leg.wall):>8} "
                     f"{seconds(median(leg.driving)):>8} {per_step:>7} {share(leg.cached_tokens, leg.input_tokens):>6} "
                     f"{f'{leg.map_only}/{leg.looks}':>10}")
    return lines


def default_runs() -> Path:
    data = os.environ.get("SID_DATA_DIR")
    if data:
        return Path(data) / "runs"
    if sys.platform == "darwin":
        return Path.home() / "Library" / "Application Support" / "SID" / "runs"
    return Path.home() / ".local" / "share" / "SID" / "runs"


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--runs", type=Path, default=None, help="the folder of runs (default: Sid's data folder)")
    parser.add_argument("--since", default="", help="only the runs that began on or after this day (YYYYMMDD) or moment (YYYYMMDD-HHMM)")
    parser.add_argument("--last", type=int, default=15, help="how many legs to list one by one")
    args = parser.parse_args(argv)
    folder = args.runs or default_runs()
    legs = read_legs(folder, args.since)
    print("\n".join(summary(legs)))
    print(ending_line(read_endings(folder, args.since)))
    if legs:
        print()
        print("\n".join(rows(legs, args.last)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
