"""Tests for packaging/agent_runs.py: what it reads of a run folder, and that it prints numbers only."""
import io
import json
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path

from support import add_path, load

add_path("packaging")
runs = load("sid_agent_runs", "packaging/agent_runs.py")

SECRET = "Book the dentist for Sora at https://clinic.example/booking"


def write_leg(folder: Path, finished: bool, map_only: bool) -> None:
    folder.mkdir(parents=True)
    (folder / "session.json").write_text(json.dumps({
        "started": "2026-12-11T18:00:00.000Z", "model": "claude-haiku-5-5", "start": {"goal": SECRET},
    }))
    (folder / "state.json").write_text(json.dumps({
        "step": 2, "finished": finished, "lastStatus": "done" if finished else "working", "goal": SECRET,
        "savedAt": "2026-12-11T18:00:20.000Z", "task": {"skills": [{}, {}, {}]},
        "usage": {"inputTokens": 80000, "cachedTokens": 60000, "cacheWriteTokens": 10000},
    }))
    for step, latency in [(1, 6000), (2, 8000)]:
        (folder / f"{step}.model.json").write_text(json.dumps([
            {"kind": "decision", "latencyMs": 500, "messages": [SECRET]},
            {"latencyMs": latency, "historyTokens": 45000 if step == 2 else 10000, "historyBudget": 40000,
             "content": SECRET},
        ]))
        note = "Chromium could only provide the page map for this look." if map_only and step == 2 else ""
        (folder / f"{step:03}.json").write_text(json.dumps({"observation": {"notes": [note]}}))
        (folder / f"{step}.page.txt").write_text(SECRET)
    # A later step's prompt holds an earlier note in its history: it is no look without a picture.
    (folder / "3.model.json").write_text(json.dumps([{"messages": ["could only provide the page map"]}]))
    records = [
        {"phase": "observe.attempt", "ok": False, "elapsedMs": 9000, "failure": SECRET},
        {"phase": "observe.attempt", "ok": True, "elapsedMs": 400, "failure": None},
        {"phase": "action.start", "action": SECRET},
        {"phase": "actions", "requested": 2, "elapsedMs": 500, "results": [SECRET]},
        {"phase": "observe.attempt", "ok": True, "elapsedMs": 600.0, "failure": None},
        {"phase": "actions", "requested": 0, "elapsedMs": 0, "results": []},
        {"phase": "actions", "requested": 1, "elapsedMs": 2500, "results": [SECRET]},
    ]
    # A run that is cut off leaves half a line.
    lines = [json.dumps(record) for record in records] + ['{"phase": "ob']
    (folder / "diagnostics.jsonl").write_text("\n".join(lines))


class AgentRunsTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        write_leg(self.root / "20261210-090000-aaaa" / "leg", finished=True, map_only=False)
        write_leg(self.root / "20261211-120000-bbbb" / "leg", finished=False, map_only=True)
        (self.root / "20261211-130000-cccc" / "files").mkdir(parents=True)  # a run with a file that never reached a leg

    def tearDown(self):
        self.temp.cleanup()

    def test_a_leg_is_read_from_its_files(self):
        leg = runs.read_leg("r", self.root / "20261211-120000-bbbb" / "leg")
        self.assertEqual((leg.steps, leg.finished, leg.model), (2, False, "claude-haiku-5-5"))
        self.assertEqual(leg.driving, [6.0, 8.0])
        self.assertEqual(leg.decisions, [0.5, 0.5])
        self.assertEqual((leg.looks, leg.map_only, leg.history_over_budget, leg.skills), (2, 1, 1, 3))
        self.assertEqual(leg.wall, 20.0)
        # A look that failed is tried again, and a step with nothing to do has no actions to time.
        self.assertEqual((leg.look_ms, leg.action_ms), ([400, 600.0], [500, 2500]))

    def test_the_summary_counts_the_legs_and_the_cache(self):
        lines = "\n".join(runs.summary(runs.read_legs(self.root)))
        self.assertIn("Legs: 2; with no end the harness recorded (stopped, closed, quit or crashed): 1 (50%)", lines)
        self.assertIn("Driving model claude-haiku-5-5: 4 calls, median 7.0 s", lines)
        self.assertIn("75% read, 12% written", lines)
        self.assertIn("Looks with no picture: 1 of 4", lines)
        self.assertIn("Driving calls with the history over its budget: 2 of 4", lines)
        self.assertIn("Looks at the page: 4, median 500 ms, p90 600 ms", lines)
        self.assertIn("Batches of actions: 4, median 1,500 ms, p90 2,500 ms", lines)

    def test_a_leg_from_before_the_times_were_kept_is_read_too(self):
        (self.root / "20261211-120000-bbbb" / "leg" / "diagnostics.jsonl").unlink()
        legs = runs.read_legs(self.root, "20261211")
        self.assertEqual((legs[0].look_ms, legs[0].action_ms), ([], []))
        self.assertIn("Looks at the page: 0, median -, p90 -", runs.summary(legs))

    def test_since_keeps_the_runs_from_that_day(self):
        legs = runs.read_legs(self.root, "20261211")
        self.assertEqual([leg.run for leg in legs], ["20261211-120000-bbbb"])

    def test_since_keeps_the_runs_from_that_moment_of_a_day(self):
        # A build that came in at 11:00 parts the day's runs: the one begun at 12:00 is after it, none after 12:30.
        legs = runs.read_legs(self.root, "20261211-1100")
        self.assertEqual([leg.run for leg in legs], ["20261211-120000-bbbb"])
        self.assertEqual(runs.read_legs(self.root, "20261211-1230"), [])

    def test_nothing_a_run_was_asked_or_saw_is_printed(self):
        out = io.StringIO()
        with redirect_stdout(out):
            self.assertEqual(runs.main(["--runs", str(self.root)]), 0)
        printed = out.getvalue()
        self.assertIn("20261211-120000-bbbb", printed)
        self.assertNotIn("dentist", printed)
        self.assertNotIn("clinic.example", printed)

    def test_how_each_run_ended_is_counted_from_its_folder(self):
        (self.root / "20261211-120000-bbbb" / "ending.json").write_text(json.dumps({"cause": "stopped", "said": SECRET}))
        (self.root / "20261211-130000-cccc" / "ending.json").write_text(json.dumps({"cause": "running"}))
        counts = runs.read_endings(self.root)
        self.assertEqual(counts, {"not recorded": 1, "stopped": 1, "running": 1})
        self.assertEqual(runs.ending_line(counts), "Runs by how they ended: 1 stopped, 1 running, 1 not recorded")
        out = io.StringIO()
        with redirect_stdout(out):
            runs.main(["--runs", str(self.root), "--since", "20261211"])
        self.assertIn("Runs by how they ended: 1 stopped, 1 running", out.getvalue())
        self.assertNotIn("dentist", out.getvalue())

    def test_a_folder_with_no_runs_says_so(self):
        self.assertEqual(runs.summary(runs.read_legs(self.root / "missing")), ["No run folders."])


if __name__ == "__main__":
    unittest.main()
