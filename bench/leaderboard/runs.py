"""The runs the page started, kept on disk: one folder each, with what was asked, how it stands, its log and the
`results.json` its process writes. Nothing here goes into a repository."""

from __future__ import annotations

import json
import os
import signal
import subprocess
import threading
from datetime import datetime
from pathlib import Path

import bu_bench
import catalog

# What of `results.json` is a run's score. Never its tasks, answers or errors.
SUMMARY = ("driving", "app", "harness", "tasks", "scored", "carried_out", "score", "whole", "cost", "cost_per_task",
           "median_seconds", "total", "adjusted", "ignored", "corrected", "rerun")


def read(path: Path) -> dict:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError):
        return {}


# Why a task that waited for a person who never came is left out of the score.
UNANSWERED = {"en": "handed to a person, and nobody answered", "ko": "사람에게 넘겼지만 응답이 없어 점수에서 제외"}


def reviewed(results: list[dict], review: dict) -> list[dict]:
    """The results as a person ruled on them. A run's `review.json` names tasks: `score` replaces the judge's verdict,
    which is kept as `judged`, and `ignore` leaves the task unscored; `why` says it for the page. `rerun` says that the
    result is of a later try than the run's own (`merge.py`), whatever its score."""
    shown = []
    for result in results:
        ruling = review.get(result["task_id"])
        if result.get("cut") == "hands" and not (ruling and "score" in ruling):
            ruling = {"why": UNANSWERED, **(ruling or {}), "ignore": True}
        if ruling and "rerun" in ruling:
            result = {**result, "rerun": ruling["rerun"]}
        if ruling and (ruling.get("ignore") or "score" in ruling):
            judged = result.get("score")
            result = {key: value for key, value in result.items() if key != "score"}
            result.update(judged=judged, why=ruling.get("why"))
            if ruling.get("ignore"):
                result["ignored"] = True
            else:
                result.update(score=ruling["score"], corrected=True)
        shown.append(result)
    return shown


def stop_tree(process: subprocess.Popen) -> None:
    """Ends a process this server started, with the browsers it started."""
    if os.name == "nt":
        subprocess.run(["taskkill", "/T", "/F", "/PID", str(process.pid)], capture_output=True)
    else:
        os.killpg(process.pid, signal.SIGTERM)


class Runs:
    def __init__(self, root: Path, launch=subprocess.Popen, stop=stop_tree):
        self.root, self.launch, self.stop_tree = root, launch, stop
        self.folder = root / "runs"
        self.folder.mkdir(parents=True, exist_ok=True)
        self.lock = threading.Lock()
        self.running: dict[str, subprocess.Popen] = {}
        # A run that says it is running belonged to a server that is gone.
        for run in self.records():
            if run["state"] == "running":
                bu_bench.write(self.folder / run["id"] / "run.json", {**run, "state": "stopped"})

    def records(self) -> list[dict]:
        found = (read(path) for path in self.folder.glob("*/run.json"))
        return sorted((run for run in found if run.get("id")), key=lambda run: run["id"], reverse=True)

    def listed(self) -> list[dict]:
        """Every run, newest first, with the score of what has ended of it."""
        runs = []
        for run in self.records():
            folder = self.folder / run["id"]
            results = read(folder / "results.json")
            if review := read(folder / "review.json"):
                ruled = reviewed(results.get("results", []), review)
                again = bu_bench.summary(ruled)
                del again["tasks"]  # How many were asked for, ended or not.
                results = {**results, **again, "ignored": sum("ignored" in result for result in ruled),
                           "corrected": sum("corrected" in result for result in ruled),
                           "rerun": sum("rerun" in result for result in ruled), "results": ruled}
            summary = {key: results[key] for key in SUMMARY if key in results}
            failures = [result["error"] for result in results.get("results", []) if "error" in result]
            # A task has a folder from the moment it starts and a line in the results once it has ended.
            progress = {"done": len(results.get("results", [])), "started": sum(path.is_dir() for path in folder.iterdir()),
                        "planned": results.get("tasks") or run.get("settings", {}).get("tasks")}
            runs.append({**run, "summary": summary, "progress": progress, "failed": len(failures),
                         "problem": self.problem(run, failures)})
        return runs

    def detail(self, run_id: str) -> dict | None:
        """One run with each task's line and the end of its log. Only a run that is listed is looked for on disk."""
        run = next((one for one in self.listed() if one["id"] == run_id), None)
        if not run:
            return None
        folder = self.folder / run["id"]
        try:
            log = (folder / "log.txt").read_text(encoding="utf-8", errors="replace").splitlines()[-200:]
        except OSError:
            log = []
        results = reviewed(read(folder / "results.json").get("results", []), read(folder / "review.json"))
        return {**run, "results": results, "log": log}

    def problem(self, run: dict, failures: list[str]) -> str:
        """Why a run that did not go well did not."""
        if failures:
            return failures[-1][:300]
        if run["state"] != "failed":
            return ""
        try:
            lines = (self.folder / run["id"] / "log.txt").read_text(encoding="utf-8", errors="replace").strip().splitlines()
        except OSError:
            return ""
        return "\n".join(lines[-3:])[:300]

    def start(self, suite: catalog.Suite, settings: dict, resume: str | None = None) -> dict:
        """Starts a run, or goes on with one that stopped: what was carried out or scored before is not paid for again."""
        with self.lock:
            if any(run["suite"] == suite.id and run["id"] in self.running for run in self.records()):
                raise ValueError(f"A run of {suite.name} is already going.")
            now = datetime.now()
            if resume:
                run = next((one for one in self.records() if one["id"] == resume and one["suite"] == suite.id), None)
                if not run:
                    raise ValueError("There is no such run.")
                settings = run["settings"]
            else:
                name = f"{now:%Y%m%d-%H%M%S}-{suite.id}"
                # Two in one second are two runs: a folder taken over would hand the old scores to the new one.
                while (self.folder / name).exists():
                    name += "-again"
                run = {"id": name, "suite": suite.id, "board": suite.board,
                       "name": suite.name, "started": now.isoformat(timespec="seconds"), "settings": settings,
                       "official": suite.official, "note": suite.note,
                       "judge": settings.get("judge") or suite.model or suite.judge}
            folder = self.folder / run["id"]
            folder.mkdir(exist_ok=True)
            run = {**run, "state": "running"}
            bu_bench.write(folder / "run.json", run)
            environment = {**os.environ, "PYTHONUTF8": "1", "PYTHONUNBUFFERED": "1"}
            log = open(folder / "log.txt", "ab")
            try:
                process = self.launch(
                    catalog.command(suite, self.root, folder, settings), stdout=log, stderr=subprocess.STDOUT,
                    # In the data folder, not the checkout: a benchmark's library reads the `.env` it finds from where it
                    # runs, and the checkout's is not the run's business.
                    stdin=subprocess.DEVNULL, env=environment, cwd=self.root, start_new_session=os.name != "nt")
            except OSError as error:
                log.close()
                bu_bench.write(folder / "run.json", {**run, "state": "failed"})
                raise ValueError(f"The run could not be started: {error}") from None
            self.running[run["id"]] = process
        threading.Thread(target=self.watch, args=(run, process, log), daemon=True).start()
        return run

    def watch(self, run: dict, process: subprocess.Popen, log) -> None:
        code = process.wait()
        log.close()
        with self.lock:
            self.running.pop(run["id"], None)
            path = self.folder / run["id"] / "run.json"
            # A stop was written already, and the process's ending says nothing against it.
            if read(path).get("state") == "running":
                bu_bench.write(path, {**run, "state": "failed" if code else "done"})

    def stop(self, run_id: str) -> None:
        with self.lock:
            process = self.running.get(run_id)
            if not process:
                raise ValueError("That run is not going.")
            path = self.folder / run_id / "run.json"
            bu_bench.write(path, {**read(path), "state": "stopped"})
            self.stop_tree(process)

    def close(self) -> None:
        for run_id in list(self.running):
            try:
                self.stop(run_id)
            except ValueError:
                pass
