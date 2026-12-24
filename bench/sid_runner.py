#!/usr/bin/env python3
"""Carries out one benchmark task with the Sid app and prints how it went, as JSON (`bu_bench.carry_out` reads it).

The task comes as JSON on the standard input: `task`, `runs` (a folder), `driving` (a model) and `minutes`. Sid is
started as a program's own (`SID_AUTOMATION=1`, with a new data folder in the temporary folder) and in bench mode
(`SID_BENCH_TASK`, crates/desktop/src/app/bench.rs): it types the task into its agent panel, writes how it went and
quits. Sid reads its model key from OPENROUTER_API_KEY. The person's own Sid and its data are never touched.

A built Sid is looked for under `target/` (`python packaging/build.py`), or is named with SID_EXE."""

from __future__ import annotations

import functools
import json
import mmap
import os
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import deliverables

REPOSITORY = Path(__file__).resolve().parent.parent
# What of this process's environment a Sid under test is given: what the system needs, and nothing of the tools that
# started it, so that a run does not depend on where it was started from.
PASSED = {name.upper() for name in (
    "SystemRoot", "SystemDrive", "windir", "ComSpec", "PATH", "PATHEXT", "TEMP", "TMP", "USERPROFILE", "HOMEDRIVE",
    "HOMEPATH", "APPDATA", "LOCALAPPDATA", "ProgramData", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432",
    "CommonProgramFiles", "ALLUSERSPROFILE", "PUBLIC", "COMPUTERNAME", "USERNAME", "USERDOMAIN", "OS",
    "NUMBER_OF_PROCESSORS", "PROCESSOR_ARCHITECTURE", "SESSIONNAME", "DriverData", "HOME", "USER", "LANG", "LC_ALL",
    "TMPDIR", "DISPLAY", "WAYLAND_DISPLAY", "XAUTHORITY", "XDG_RUNTIME_DIR", "XDG_DATA_HOME", "XDG_CONFIG_HOME",
    "DBUS_SESSION_BUS_ADDRESS",
    # A model key already in hand; without one, Sid reads the person's saved keys itself (app/bench.rs).
    "OPENROUTER_API_KEY", "OPENAI_API_KEY")}
# Where the task begins: a neutral page, as the request typed by a person may be on any.
START = "https://example.com"
# What Sid is given beyond the task's own time to open, to stop its run and to quit.
GRACE_SECONDS = 150
# Once Sid has said how the task went, what it is given to quit; a Sid whose engine hangs never does.
QUIT_SECONDS = 30
SETTLE_SECONDS = 15
LOOK_SECONDS = 2
# What Sid's diagnostics log says of a main thread that did not come back.
HUNG = "still has not returned"
# How many Sids are started for a task when one hangs before it has seen a page: on Windows the app sometimes hangs
# as its window is first laid out.
STARTS = 8
# What `packaging/build.py` leaves on each system.
BUILT = {
    "win32": "target/SID-windows/SID.exe",
    "darwin": "target/SID.app/Contents/MacOS/SID",
    "linux": "target/SID-linux/sid",
}


def find_sid(repository: Path = REPOSITORY, env=os.environ, system: str = sys.platform) -> Path | None:
    """The Sid to test: the one SID_EXE names, else this checkout's build."""
    named = env.get("SID_EXE")
    built = BUILT.get(system)
    path = Path(named) if named else repository / built if built else None
    return path if path and path.is_file() else None


@functools.lru_cache(maxsize=4)
def _names_the_task(path: Path, written: int) -> bool:
    with open(path, "rb") as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as held:
        return held.find(b"SID_BENCH_TASK") >= 0


def has_bench_mode(sid: Path) -> bool:
    """Whether this build reads a benchmark's task. One that does not would open and wait for a person, so it is not
    started. Read from the build's own code: on Windows that is SID.dll, beside the program."""
    files = (sid.with_name("SID.dll"), sid)
    return any(file.is_file() and file.stat().st_size and _names_the_task(file, file.stat().st_mtime_ns) for file in files)


def version(repository: Path = REPOSITORY) -> str:
    """The version this checkout builds."""
    import tomllib

    try:
        with open(repository / "Cargo.toml", "rb") as file:
            return tomllib.load(file)["workspace"]["package"]["version"]
    except (OSError, KeyError, tomllib.TOMLDecodeError):
        return ""


def clear(folder: Path) -> None:
    def writable(function, path, _):
        os.chmod(path, stat.S_IWRITE)
        function(path)

    if folder.exists():
        shutil.rmtree(folder, onexc=writable)


def stop_tree(process: subprocess.Popen) -> None:
    """Ends a Sid this runner started, with the processes of its engine."""
    if os.name == "nt":
        subprocess.run(["taskkill", "/T", "/F", "/PID", str(process.pid)], capture_output=True)
    else:
        os.killpg(process.pid, signal.SIGKILL)


def stuck_at_start(data: Path) -> bool:
    """Whether this Sid's main thread hung before the agent recorded a step: it has done nothing of the task."""
    log = data / "chromium/diagnostics.log"
    if not log.is_file() or HUNG not in log.read_text(encoding="utf-8", errors="replace"):
        return False
    return not any(path.stem.isdigit() for path in data.glob("runs/*/*/*.json"))


def wait_for(process, outcome: Path, seconds: float | None, stop, clock=time.monotonic, stuck=lambda: False) -> bool:
    """Waits until Sid has ended. One that has told its outcome and stays, or is past its time, is ended. Says whether
    Sid was ended because it was stuck at its start."""
    until = clock() + seconds if seconds else None
    while True:
        try:
            process.wait(LOOK_SECONDS)
            return False
        except subprocess.TimeoutExpired:
            pass
        if outcome.is_file():
            try:
                process.wait(QUIT_SECONDS)
                return False
            except subprocess.TimeoutExpired:
                break
        if stuck():
            stop(process)
            process.wait()
            return True
        if until and clock() >= until:
            break
    stop(process)
    process.wait()
    return False


def keep_diagnostics(data: Path, runs: Path) -> bool:
    """Keeps Sid's own log of the launch, and says whether its main thread was stuck in it."""
    log = data / "chromium/diagnostics.log"
    if not log.is_file():
        return False
    shutil.copyfile(log, runs / "sid-diagnostics.log")
    return HUNG in log.read_text(encoding="utf-8", errors="replace")


def outlived(runs: Path, clock=time.time, wait=time.sleep) -> dict | None:
    """The outcome of a Sid that is still at this task though the run it was started for was ended, to change which tasks
    that run holds. `outlived.json` says until when it may take. None when there is no such Sid, or it told nothing by
    then: the task is done anew."""
    mark, told = runs / "outlived.json", runs / "sid-outcome.json"
    if not mark.is_file():
        return None
    until = json.loads(mark.read_text(encoding="utf-8"))["until"]
    while not told.is_file() and clock() < until:
        wait(LOOK_SECONDS)
    mark.unlink()
    if not told.is_file():
        return None
    # The runner that started it puts the records in their place once Sid has ended.
    wait(QUIT_SECONDS + SETTLE_SECONDS)
    outcome, log = json.loads(told.read_text(encoding="utf-8")), runs / "sid-diagnostics.log"
    kept = runs / Path(outcome.get("folder") or "none").name
    if kept.is_dir():
        outcome["folder"] = str(kept)
    if (runs / "files").is_dir():
        outcome["files"] = str(runs / "files")
    outcome["hung"] = log.is_file() and HUNG in log.read_text(encoding="utf-8", errors="replace")
    return {**outcome, "restarts": len(list(runs.glob("sid-diagnostics-*.log")))}


def run(asked: dict, sid: Path, launch=subprocess.Popen, stop=stop_tree, clock=time.monotonic) -> dict:
    """Does the task in a Sid of its own, starting a new one for one that hangs before its first step."""
    runs = Path(asked["runs"]).resolve()
    runs.mkdir(parents=True, exist_ok=True)
    if told := outlived(runs):
        return told
    for start in range(1, STARTS + 1):
        outcome = attempt(asked, sid, runs, launch, stop, clock, start)
        if outcome is not None:
            return {**outcome, "restarts": start - 1}
    raise AssertionError("the last start is never given up for another")


def attempt(asked: dict, sid: Path, runs: Path, launch, stop, clock, start: int) -> dict | None:
    """One Sid for the task: its outcome, with the run's records and log kept and the rest of its data removed. None
    when it hung before its first step and another is to be started."""
    # A short path of its own: a browser's profile nests deep, and Windows stops a path at 260 characters.
    data = Path(tempfile.mkdtemp(prefix="sid-bench-"))
    # The driving model the run is asked for, which thinks before each step (Sid's own default is that it does not), and no
    # question the agent can settle by itself.
    (data / "agent.json").write_text(json.dumps({"driving": asked["driving"], "decides": True, "thinking": True}), encoding="utf-8")
    outcome_file, task_file = runs / "sid-outcome.json", runs / "sid-task.json"
    outcome_file.unlink(missing_ok=True)
    minutes = asked.get("minutes")
    task_file.write_text(
        json.dumps({"task": asked["task"], "out": str(outcome_file), "minutes": minutes}), encoding="utf-8")
    env = {name: value for name, value in os.environ.items() if name.upper() in PASSED}
    env.update(SID_AUTOMATION="1", SID_DATA_DIR=str(data), SID_BENCH_TASK=str(task_file))
    # The names of what was not passed on, never their values: what to look at when a run depends on where it began.
    (runs / "withheld-env.txt").write_text(
        "\n".join(sorted(name for name in os.environ if name.upper() not in PASSED)), encoding="utf-8")
    try:
        with open(runs / "sid.log", "ab") as log:
            process = launch([str(sid), START], env=env, stdin=subprocess.DEVNULL, stdout=log, stderr=log,
                             start_new_session=os.name != "nt")
            again = start < STARTS
            stuck = wait_for(process, outcome_file, minutes * 60 + GRACE_SECONDS if minutes else None, stop, clock,
                             lambda: again and stuck_at_start(data))
        hung = keep_diagnostics(data, runs)
        if stuck:
            shutil.move(str(runs / "sid-diagnostics.log"), str(runs / f"sid-diagnostics-{start}.log"))
            return None
        try:
            outcome = json.loads(outcome_file.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError):
            why = "Sid's main thread stopped responding" if hung else "Sid ended without saying how the task went"
            raise RuntimeError(f"{why}: see {runs}") from None
        outcome["hung"] = hung
        if outcome.get("folder"):
            made = Path(outcome["folder"])
            kept = runs / made.name
            if made.is_dir() and not kept.exists():
                shutil.move(str(made), str(kept))
                outcome["folder"] = str(kept)
        # What the agent made for the person is in the chat's folder, which goes with the profile.
        if files := deliverables.keep(data / "agent-chats", runs / "files"):
            outcome["files"] = str(files)
        return outcome
    finally:
        # A profile is large, and the next task has a new one.
        try:
            clear(data)
        except OSError as error:
            print(f"the profile could not be removed: {error}", file=sys.stderr)


def main() -> int:
    asked = json.load(sys.stdin)
    sid = find_sid()
    if not sid:
        raise SystemExit("No built Sid: run `python packaging/build.py`, or name one with SID_EXE.")
    if not has_bench_mode(sid):
        raise SystemExit(f"{sid} was built without bench mode: run `python packaging/build.py` again.")
    # ASCII, so that the reader gets it whole whatever this system's encoding is.
    print(json.dumps(run(asked, sid)))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
