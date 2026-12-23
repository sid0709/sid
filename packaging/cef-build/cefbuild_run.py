"""Running the commands of a stage, with a log, a heartbeat and retries (split out of build.py)."""

from __future__ import annotations

import os
import platform
import re
import shutil
import signal
import subprocess
import time
from pathlib import Path
from typing import List, Optional, Tuple

from cefbuild_config import Failure
from cefbuild_system import human_seconds, parse_ninja_progress
from cefbuild_context import Context, Step


# ---- Running commands --------------------------------------------------------------------------


def run_step(ctx: Context, step: Step, log_path: Path, say=print) -> None:
    """Runs one command with its output going to a log (and a heartbeat to the console), retrying a step that
    is marked retryable (network) after a pause. Stops the whole process group on Ctrl-C."""
    attempts = step.retries + 1
    for attempt in range(1, attempts + 1):
        label = step.label + (f" (attempt {attempt} of {attempts})" if attempts > 1 and attempt > 1 else "")
        say(f"==> {step.stage}: {label}")
        say(f"    {step.shown()}")
        status = execute(ctx, step, log_path, say)
        if status == 0:
            return
        if attempt < attempts:
            say(f"    failed with status {status}; trying again in 30 seconds (the step continues where it stopped)")
            time.sleep(30)
    raise Failure(f"{step.stage}: {step.label} failed (see {log_path})")


def execute(ctx: Context, step: Step, log_path: Path, say) -> int:
    log_path.parent.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ)
    env.update(step.env)
    argv = list(step.argv)
    if platform.system() == "Windows" and argv and argv[0].endswith(".bat"):
        argv = ["cmd", "/c", *argv]
    creation = {}
    if platform.system() == "Windows":
        creation["creationflags"] = subprocess.CREATE_NEW_PROCESS_GROUP  # type: ignore[attr-defined]
    else:
        creation["start_new_session"] = True
    started = time.time()
    last_beat = started
    tail: List[str] = []
    progress: Optional[Tuple[int, int]] = None
    try:
        process = subprocess.Popen(argv, cwd=str(step.cwd), env=env, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                                   stderr=subprocess.STDOUT, universal_newlines=True, bufsize=1, errors="replace", **creation)
    except OSError as error:
        say(f"    could not start {argv[0]}: {error}")
        return 127
    try:
        with log_path.open("a", encoding="utf-8", errors="replace") as log:
            log.write(f"\n==== {time.strftime('%Y-%m-%d %H:%M:%S')} {step.shown()}\n")
            assert process.stdout is not None
            for line in process.stdout:
                log.write(line)
                log.flush()
                text = line.rstrip("\n")
                tail.append(text)
                del tail[:-40]
                found = parse_ninja_progress(text)
                if found:
                    progress = found
                interesting = ctx.options.verbose or re.search(r"\b(error|FAILED|Traceback|fatal)\b", text, re.IGNORECASE)
                if interesting:
                    say("    " + text[:200])
                now = time.time()
                if now - last_beat >= 60:
                    last_beat = now
                    if progress:
                        done, total = progress
                        rate = (now - started) / max(done, 1)
                        say(f"    [{done:,}/{total:,}] {done / total:.0%}  {human_seconds(now - started)} elapsed, "
                            f"about {human_seconds(rate * (total - done))} left (rough)")
                    else:
                        say(f"    still running, {human_seconds(now - started)} elapsed: {text[:100]}")
        status = process.wait()
    except KeyboardInterrupt:
        stop_group(process)
        raise
    finally:
        if process.stdout is not None:
            process.stdout.close()
    if status != 0:
        say("    last output:")
        for line in tail[-12:]:
            say("      " + line[:200])
    return status


def stop_group(process: "subprocess.Popen") -> None:
    try:
        if platform.system() == "Windows":
            process.terminate()
        else:
            os.killpg(process.pid, signal.SIGTERM)
        process.wait(timeout=30)
    except Exception:
        try:
            process.kill()
        except Exception:
            pass


def start_caffeinate(say) -> Optional["subprocess.Popen"]:
    """Keeps the machine awake for as long as this script runs: caffeinate on the Mac (it exits when its watched
    process does), an execution state on Windows (the system drops it with the process)."""
    if platform.system() == "Windows":
        import ctypes
        # ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED. The display too: a Modern Standby PC that turns it
        # off stands by, which cuts the network and holds the build up.
        if ctypes.windll.kernel32.SetThreadExecutionState(0x80000003):
            say("The screen and the PC stay on while the build runs. Locking or closing it still makes it stand by.")
        return None
    if platform.system() != "Darwin" or not shutil.which("caffeinate"):
        return None
    say("caffeinate -i -m: the Mac will not sleep while the build runs")
    return subprocess.Popen(["caffeinate", "-i", "-m", "-w", str(os.getpid())], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
