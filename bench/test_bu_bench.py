"""The connection to the benchmark, with a benchmark and a runner of the test's own: nothing is downloaded or paid.

    python -B -m unittest discover -s bench
"""

import asyncio
import base64
import contextlib
import io
import json
import os
import stat
import sys
import tempfile
import unittest
from pathlib import Path

import bu_bench
import evidence

# The benchmark's module, as far as the script uses it: four tasks, and a judge that keeps what it was given.
EVALUATION = '''
import json
CALLS = []
def load_tasks(benchmark):
    return [{"task_id": f"t{n}", "confirmed_task": f"What does kettle {n} cost?"} for n in (1, 2, 3, 4)]
def create_judge(benchmark):
    return "the judge"
async def judge_trace(task, trace, llm, benchmark, *, artifact_dir=None):
    CALLS.append((task["task_id"], trace, llm, benchmark))
    return {"score": 1.0 if task["task_id"] == "t1" else 0.5}
'''

# A runner that keeps a record as `record::trace` does. It fails at the third task, and the fourth never comes to a page.
RUNNER = '''#!{python}
import json, os, pathlib, sys
asked = json.load(sys.stdin)
if "kettle 3" in asked["task"]:
    sys.exit("no browser")
if "kettle 4" in asked["task"]:
    print(json.dumps({{"answer": "No credit is left.", "done": False, "cut": "ended", "seconds": 1.0, "cost": 0.0, "folder": asked["runs"]}}))
    sys.exit()
assert "OPENAI_API_KEY" not in os.environ
with open(os.path.join(asked["runs"], "asked.jsonl"), "a") as kept:
    kept.write(json.dumps(asked) + "\\n")
folder = pathlib.Path(asked["runs"], "20260101-000000-aaaa")
leg = folder / "leg"
leg.mkdir(parents=True)
(leg / "001.json").write_text(json.dumps({{"message": "Reading.", "actions": [], "answer": "20 euros"}}))
(leg / "001.page.txt").write_text("The price is 20 euros.")
print(json.dumps({{"answer": "20 euros", "done": True, "cut": "", "seconds": 3.0, "cost": 0.25, "folder": str(folder)}}))
'''


def kept(folder, name, step, shown=None, page=None, picture=None):
    """One step of a run's record."""
    folder.mkdir(parents=True, exist_ok=True)
    (folder / f"{name}.json").write_text(json.dumps(step))
    if shown is not None:
        calls = [{"messages": [{"role": "system", "text": "the rules"}, {"role": "user", "text": shown}]}, {"kind": "decision", "messages": []}]
        (folder / f"{name}.model.json").write_text(json.dumps(calls))
    if page is not None:
        (folder / f"{name}.page.txt").write_text(page)
    if picture is not None:
        (folder / f"{name}.jpg").write_bytes(picture)


class Evidence(unittest.TestCase):
    def setUp(self):
        self.root = tempfile.TemporaryDirectory()
        self.addCleanup(self.root.cleanup)
        self.folder = Path(self.root.name, "run")
        self.outcome = {"done": True, "cut": "", "answer": "It costs 20 euros.", "folder": str(self.folder)}

    def test_each_step_says_what_was_shown_and_then_what_was_done_with_its_picture(self):
        leg = self.folder / "leg"
        click = {"id": "s1a1", "kind": "click", "x": 4, "y": 5, "label": "Kettle", "check": ""}
        kept(leg, "001", {"message": "Opening the kettle.", "actions": [click]}, shown="Page: Shop\nlink \"Kettle\"", picture=b"one")
        kept(leg, "002", {"message": "Found it.", "answer": "20 euros", "actions": []}, shown="Page: Shop\nThe price is 20 euros.", picture=b"two")
        (leg / "closing.jpg").write_bytes(b"last")
        trace = evidence.trace("What does it cost?", self.outcome)
        first, second, last = trace["agent_steps"]
        self.assertIn('link "Kettle"', first)
        self.assertNotIn("the rules", first)
        self.assertIn('Action: {"kind": "click", "label": "Kettle"}', first)
        self.assertLess(first.index("link"), first.index("The agent said: Opening the kettle."))
        self.assertIn("The price is 20 euros.", second)
        self.assertNotIn("Page: Shop", second)
        self.assertIn("[1 lines as in the step before]", second)
        self.assertIn("as the run left it", last)
        self.assertEqual(trace["screenshot_steps"], [1, 2, 3])
        self.assertEqual([base64.b64decode(picture) for picture in trace["screenshots_b64"]], [b"one", b"two", b"last"])
        self.assertEqual((trace["final_result"], trace["screenshot_timing"]), ("It costs 20 euros.", "before"))

    def test_a_step_the_harness_took_by_itself_shows_its_page_and_results(self):
        step = {"title": "Shop", "url": "https://shop.example/", "message": "", "actions": [], "results": [{"id": "s1a1", "ok": True}]}
        kept(self.folder / "leg", "001", step, page="The price is 20 euros.")
        shown = evidence.trace("", self.outcome)["agent_steps"][0]
        for part in ("Page: Shop (https://shop.example/)", "The price is 20 euros.", '"ok": true'):
            self.assertIn(part, shown)

    def test_the_browser_runs_of_a_request_are_told_in_the_order_they_began(self):
        for name, started in (("aa", "2026-01-01T10:00:00Z"), ("bb", "2026-01-01T09:00:00Z")):
            kept(self.folder / name, "001", {"message": name, "actions": []}, shown=name)
            (self.folder / name / "session.json").write_text(json.dumps({"started": started}))
        steps = evidence.trace("", self.outcome)["agent_steps"]
        self.assertIn("bb", steps[0])
        self.assertIn("aa", steps[1])

    def test_a_long_record_keeps_every_step_within_what_the_judge_reads(self):
        for n in range(1, 21):
            kept(self.folder / "leg", f"{n:03}", {"message": f"step {n}", "actions": []}, shown=f"start {n}\n" + f"{n} filler\n" * 20_000 + f"end {n}")
        steps = evidence.trace("", self.outcome)["agent_steps"]
        self.assertLess(sum(map(len, steps)), 700_000)
        for n, step in enumerate(steps, 1):
            for part in (f"start {n}", f"end {n}", f"step {n}", "characters left out"):
                self.assertIn(part, step)

    def test_the_room_short_steps_leave_goes_to_the_long_ones(self):
        for n in range(1, 31):
            text = "\n".join(f"line {i} of the document" for i in range(8_000)) if n == 7 else f"short {n}"
            kept(self.folder / "leg", f"{n:03}", {"message": f"step {n}", "actions": []}, shown=text)
        long = evidence.trace("", self.outcome)["agent_steps"][6]
        self.assertGreater(len(long), evidence.ALL_STEPS // 30)
        self.assertIn("line 4000 of the document", long)
        self.assertNotIn("characters left out", long)

    def test_the_longest_a_step_may_be_fills_the_room_and_no_more(self):
        self.assertEqual(evidence.longest([10, 20, 30], 100), 30)
        self.assertEqual(evidence.longest([10, 100, 100], 110), 50)
        self.assertEqual(evidence.longest([100, 100], 100), 50)
        self.assertEqual(evidence.longest([], 100), 0)

    def test_a_run_that_was_cut_short_says_so_with_its_last_words(self):
        kept(self.folder / "leg", "001", {"message": "I found two of three.", "actions": []}, shown="")
        said = evidence.trace("", {**self.outcome, "done": False, "cut": "time", "answer": "Stopped."})["final_result"]
        self.assertIn("ended before it answered (time)", said)
        self.assertIn("I found two of three.", said)

    def test_a_request_answered_with_no_browser_has_no_steps(self):
        trace = evidence.trace("", {**self.outcome, "folder": None})
        self.assertEqual((trace["agent_steps"], trace["screenshots_b64"]), ([], []))


class Benchmark(unittest.TestCase):
    def setUp(self):
        self.root = tempfile.TemporaryDirectory()
        self.addCleanup(self.root.cleanup)
        root = Path(self.root.name)
        clone, self.out, runner = root / "benchmark", root / "out", root / "runner"
        clone.mkdir()
        (clone / "evaluation.py").write_text(EVALUATION)
        runner.write_text(RUNNER.format(python=sys.executable))
        runner.chmod(runner.stat().st_mode | stat.S_IXUSR)
        if os.name == "nt":  # Windows runs no script by its first line.
            script, runner = runner, root / "runner.cmd"
            runner.write_text(f'@"{sys.executable}" "{script}"\n')
        self.asked = ["--benchmark", str(clone), "--out", str(self.out), "--runner", str(runner), "--parallel", "2"]
        keys = {name: os.environ.get(name) for name in ("OPENROUTER_API_KEY", "OPENAI_API_KEY")}
        os.environ.update(OPENROUTER_API_KEY="one", OPENAI_API_KEY="two")
        self.addCleanup(lambda: [os.environ.pop(name) if value is None else os.environ.update({name: value}) for name, value in keys.items()])
        self.addCleanup(lambda: sys.modules.pop("evaluation", None))
        self.addCleanup(setattr, sys, "path", list(sys.path))

    def run_it(self, *more):
        said = io.StringIO()
        with contextlib.redirect_stdout(said):
            code = asyncio.run(bu_bench.main(bu_bench.arguments([*self.asked, *more])))
        return code, said.getvalue()

    def test_the_tasks_are_carried_out_scored_and_summed_up_and_a_failure_is_no_zero(self):
        self.assertEqual(self.run_it()[0], 0)
        told = json.loads((self.out / "results.json").read_text())
        self.assertEqual((told["tasks"], told["carried_out"], told["scored"], told["whole"], told["cut"]), (4, 2, 2, 1, {}))
        self.assertEqual((told["score"], told["cost"], told["median_seconds"]), (75.0, 0.5, 3.0))
        self.assertIn("runner failed", told["results"][2]["error"])
        self.assertIn("never saw a page: No credit is left.", told["results"][3]["error"])
        self.assertFalse((self.out / "t4/outcome.json").exists(), "it is done again the next time")
        judged = {name: rest for name, *rest in sys.modules["evaluation"].CALLS}
        trace, judge, benchmark = judged["t1"]
        self.assertEqual((sorted(judged), judge, benchmark), (["t1", "t2"], "the judge", "BU_Bench_V2"))
        self.assertIn("The price is 20 euros.", trace["agent_steps"][0])
        asked = json.loads((self.out / "t1/runs/asked.jsonl").read_text())
        self.assertEqual((asked["task"], asked["minutes"]), ("What does kettle 1 cost?", 60))

    def test_without_a_key_of_its_makers_the_judge_is_asked_through_openrouter(self):
        made = []

        class Evaluation:
            @staticmethod
            def create_judge(*given):
                made.append((*given, os.environ["OPENAI_API_KEY"]))
                return type("Judge", (), {"base_url": None})()

        self.assertIsNone(bu_bench.judge_of(Evaluation, "BU_Bench_V2").base_url, "its maker's key is there")
        for name in ("BU_Bench_V2", "Stealth_Bench_V1"):
            os.environ.pop("OPENAI_API_KEY", None)
            self.assertEqual(bu_bench.judge_of(Evaluation, name).base_url, "https://openrouter.ai/api/v1")
        self.assertEqual(made, [("BU_Bench_V2", "two"), ("BU_Bench_V2", "openai/gpt-5.6-luna", "one"), ("BU_Bench_V2", "openai/gpt-6-luna", "one")])

    def test_what_a_run_cost_is_in_its_record_when_the_time_ran_out_on_it(self):
        folder = Path(self.root.name, "run")
        folder.mkdir()
        (folder / "spent.json").write_text(json.dumps({"cost": 1.25}))
        self.assertEqual(bu_bench.spent({"cost": -0.0, "folder": str(folder)}), 1.25)
        self.assertEqual(bu_bench.spent({"cost": 0.5, "folder": None}), 0.5)
        self.assertEqual(str(bu_bench.spent({"cost": -0.0, "folder": None})), "0.0")

    def test_a_task_nobody_came_to_is_not_counted(self):
        results = [{"score": 1.0, "cost": 0.1, "seconds": 1.0, "cut": ""}, {"score": 0.0, "cost": 0.2, "seconds": 2.0, "cut": "hands"}]
        told = bu_bench.summary(results)
        self.assertEqual((told["score"], told["scored"], told["carried_out"], told["cost"]), (100.0, 1, 2, 0.3))

    def test_a_second_time_pays_for_nothing_again(self):
        self.run_it("--ids", "t1", "t2")
        first = len(sys.modules["evaluation"].CALLS)
        self.run_it("--ids", "t1", "t2")
        self.assertEqual((first, len(sys.modules["evaluation"].CALLS)), (2, 2))
        self.assertEqual(len((self.out / "t1/runs/asked.jsonl").read_text().splitlines()), 1)

    def test_runs_left_unscored_are_scored_later(self):
        self.run_it("--ids", "t1", "--no-judge")
        self.assertIsNone(json.loads((self.out / "results.json").read_text())["score"])
        self.run_it("--ids", "t1")
        self.assertEqual(json.loads((self.out / "results.json").read_text())["score"], 100.0)
        self.assertEqual(len((self.out / "t1/runs/asked.jsonl").read_text().splitlines()), 1)

    def test_a_check_runs_nothing(self):
        code, said = self.run_it("--check")
        self.assertEqual(code, 0, said)
        self.assertIn("4 tasks", said)
        self.assertIn("Everything is in place.", said)
        self.assertFalse(self.out.exists())

    def test_nothing_is_written_into_a_repository(self):
        (Path(self.root.name) / ".git").mkdir()
        code, said = self.run_it()
        self.assertEqual(code, 1)
        self.assertIn("lies in a repository", said)
        self.assertFalse(self.out.exists())

    def test_fewer_tasks_are_spread_over_the_whole_set(self):
        tasks = [{"task_id": f"t{n}"} for n in range(200)]
        few = [task["task_id"] for task in bu_bench.chosen(tasks, None, 4)]
        self.assertEqual(few, ["t0", "t50", "t100", "t150"])
        with self.assertRaises(SystemExit):
            bu_bench.chosen(tasks, ["other"], None)


if __name__ == "__main__":
    unittest.main()
