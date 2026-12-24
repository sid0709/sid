"""The runner, with a Sid of the test's own: none is started.

    python -B -m unittest discover -s bench
"""

import json
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import deliverables  # noqa: E402
import sid_runner


class Sid:
    """Stands in for the app: writes what bench mode writes, or nothing, and may stay or hang instead of ending."""

    def __init__(self, outcome=True, stays=False, hangs=False, stuck_starts=0):
        self.outcome, self.stays, self.hangs, self.pid = outcome, stays, hangs, 1
        # This many Sids hang before their first step: they say nothing and record none.
        self.stuck_starts, self.starts, self.stuck = stuck_starts, 0, False
        self.command, self.env, self.agent, self.task, self.waited, self.stopped = [], {}, {}, {}, [], False
        self.files = {}

    def __call__(self, command, env, **how):
        self.command, self.env, self.stopped = command, env, False
        self.starts += 1
        self.stuck = self.starts <= self.stuck_starts
        data = Path(env["SID_DATA_DIR"])
        self.agent = json.loads((data / "agent.json").read_text(encoding="utf-8"))
        self.task = json.loads(Path(env["SID_BENCH_TASK"]).read_text(encoding="utf-8"))
        (data / "chromium").mkdir()
        hung = self.hangs or self.stuck
        said = "hang: Chromium's work still has not returned after 32 s" if hung else "windows: 1 pages told"
        (data / "chromium/diagnostics.log").write_text(said)
        if self.outcome and not self.stuck:
            leg = data / "runs/20261223-120000-ab12/leg"
            leg.mkdir(parents=True)
            (leg / "001.json").write_text("{}")
            told = {"answer": "20 euros", "done": True, "cut": "", "seconds": 3.0, "cost": 0.25,
                    "folder": str(leg.parent)}
            Path(self.task["out"]).write_text(json.dumps(told), encoding="utf-8")
            (data / "agent-chats/20261223-ab").mkdir(parents=True)
            (data / "agent-chats/20261223-ab.json").write_text("{}")
            for name, words in self.files.items():
                (data / "agent-chats/20261223-ab" / name).write_text(words, encoding="utf-8")
        return self

    def wait(self, timeout=None):
        self.waited.append(timeout)
        if (self.stays or self.stuck) and not self.stopped:
            raise subprocess.TimeoutExpired("sid", timeout)

    def stop(self, process):
        self.stopped = True


class Runner(unittest.TestCase):
    def setUp(self):
        root = tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.root = Path(root.name)
        self.asked = {"task": "What does it cost?", "runs": str(self.root / "runs"), "driving": "a/b", "minutes": 2}

    def run_with(self, sid, clock=lambda: 0.0):
        return sid_runner.run(self.asked, Path("SID.exe"), launch=sid, stop=sid.stop, clock=clock)

    def test_sid_is_started_as_its_own_and_told_the_task_and_the_model(self):
        sid = Sid()
        outcome = self.run_with(sid)
        self.assertEqual(sid.command, ["SID.exe", sid_runner.START])
        self.assertEqual(sid.env["SID_AUTOMATION"], "1")
        self.assertEqual(sid.agent, {"driving": "a/b", "decides": True, "thinking": True})
        self.assertEqual((sid.task["task"], sid.task["minutes"]), ("What does it cost?", 2))
        self.assertEqual((outcome["answer"], outcome["hung"], sid.stopped), ("20 euros", False, False))

    def test_sid_gets_the_systems_environment_and_not_the_tools(self):
        with mock.patch.dict(sid_runner.os.environ, {"PYTHONUTF8": "1", "npm_config_x": "y", "OPENROUTER_API_KEY": "k",
                                                     "SystemRoot": "C:/Windows"}):
            sid = Sid()
            self.run_with(sid)
        names = {name.upper() for name in sid.env}
        self.assertLessEqual({"SYSTEMROOT", "OPENROUTER_API_KEY", "SID_AUTOMATION", "SID_BENCH_TASK"}, names)
        self.assertEqual(names & {"PYTHONUTF8", "NPM_CONFIG_X"}, set())
        withheld = (self.root / "runs/withheld-env.txt").read_text(encoding="utf-8").upper().splitlines()
        self.assertIn("PYTHONUTF8", withheld)

    def test_the_records_and_the_log_are_kept_and_the_profile_is_not(self):
        sid = Sid()
        kept = Path(self.run_with(sid)["folder"])
        self.assertFalse(Path(sid.env["SID_DATA_DIR"]).exists(), "the profile is removed")
        self.assertEqual(kept.parent, self.root.resolve() / "runs")
        self.assertTrue((kept / "leg/001.json").is_file())
        self.assertTrue((self.root / "runs/sid-diagnostics.log").is_file())

    def test_the_files_the_agent_made_are_kept_when_there_are_any(self):
        self.assertNotIn("files", self.run_with(Sid()))
        sid = Sid()
        sid.files = {"prices.csv": "kettle,20"}
        kept = Path(self.run_with(sid)["files"])
        self.assertEqual([path.name for path in kept.iterdir()], ["prices.csv"])
        self.assertEqual(deliverables.text(kept), "=== prices.csv (9 bytes)\nkettle,20")

    def test_a_sid_that_told_its_outcome_and_stays_is_soon_ended(self):
        sid = Sid(stays=True, hangs=True)
        outcome = self.run_with(sid)
        self.assertTrue(sid.stopped and outcome["hung"])
        self.assertEqual(sid.waited[:2], [sid_runner.LOOK_SECONDS, sid_runner.QUIT_SECONDS])

    def test_a_sid_that_hangs_before_its_first_step_is_replaced_by_another(self):
        sid = Sid(stuck_starts=2)
        outcome = self.run_with(sid)
        self.assertEqual((sid.starts, outcome["restarts"], outcome["answer"], outcome["hung"]), (3, 2, "20 euros", False))
        self.assertEqual(len(list((self.root / "runs").glob("sid-diagnostics-*.log"))), 2)

    def test_a_sid_past_its_time_is_ended_and_one_that_says_nothing_is_a_failure(self):
        sid = Sid(outcome=False, stays=True, hangs=True)
        ticks = iter(range(0, 10_000, 100))
        with self.assertRaisesRegex(RuntimeError, "stopped responding"):
            self.run_with(sid, clock=lambda: float(next(ticks)))
        self.assertTrue(sid.stopped)
        self.assertEqual(sid.starts, sid_runner.STARTS, "a Sid that hangs every time is given up")
        self.assertFalse(Path(sid.env["SID_DATA_DIR"]).exists(), "a failed run leaves no profile either")

    def test_a_sid_that_outlived_its_run_is_waited_for_and_its_records_are_taken(self):
        runs = self.root / "runs"
        told = self.run_with(Sid())  # The Sid of the run that was ended, with its records in their place.
        said = json.loads((runs / "sid-outcome.json").read_text(encoding="utf-8"))
        (runs / "sid-outcome.json").unlink()
        (runs / "outlived.json").write_text('{"until": 100}', encoding="utf-8")
        waited = []

        def wait(seconds):
            waited.append(seconds)
            (runs / "sid-outcome.json").write_text(json.dumps(said), encoding="utf-8")

        self.assertEqual(sid_runner.outlived(runs, clock=lambda: 0.0, wait=wait), told)
        self.assertEqual(waited, [sid_runner.LOOK_SECONDS, sid_runner.QUIT_SECONDS + sid_runner.SETTLE_SECONDS])
        self.assertIsNone(sid_runner.outlived(runs), "it is taken once")

    def test_a_task_whose_outlived_sid_told_nothing_is_done_anew(self):
        (self.root / "runs").mkdir()
        (self.root / "runs/outlived.json").write_text('{"until": 0}', encoding="utf-8")
        sid = Sid()
        self.assertTrue(self.run_with(sid)["done"])
        self.assertEqual(sid.starts, 1)

    def test_the_sid_tested_is_the_named_one_or_this_checkouts_build(self):
        self.assertIsNone(sid_runner.find_sid(self.root, {}, "win32"))
        built = self.root / "target/SID-windows/SID.exe"
        built.parent.mkdir(parents=True)
        built.write_text("")
        self.assertEqual(sid_runner.find_sid(self.root, {}, "win32"), built)
        self.assertIsNone(sid_runner.find_sid(self.root, {"SID_EXE": str(self.root / "none")}, "win32"))

    def test_a_build_without_bench_mode_is_told_apart(self):
        app = self.root / "SID.exe"
        app.write_bytes(b"an older build")
        self.assertFalse(sid_runner.has_bench_mode(app))
        (self.root / "SID.dll").write_bytes(b"code SID_BENCH_TASK code")
        self.assertTrue(sid_runner.has_bench_mode(app))

    def test_the_version_is_the_workspaces(self):
        (self.root / "Cargo.toml").write_text('[workspace.package]\nversion = "9.1.0"\n')
        self.assertEqual(sid_runner.version(self.root), "9.1.0")
        self.assertEqual(sid_runner.version(self.root / "none"), "")


if __name__ == "__main__":
    unittest.main()
