"""The open-data suites, on data and a judge of the test's own."""

import asyncio
import base64
import contextlib
import hashlib
import io
import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]

import bu_bench  # noqa: E402
import evidence  # noqa: E402
import judging  # noqa: E402
import suite_run  # noqa: E402
from suites import browsecomp, gaia, mind2web, odysseys, webvoyager  # noqa: E402

TRACE = {"agent_task": "Find the price.", "final_result": "20 euros", "agent_steps": ["Shown: 20 euros"],
         "screenshots_b64": ["/9j/AAAA"], "screenshot_steps": [1]}


class Temporary(unittest.TestCase):
    def setUp(self):
        root = tempfile.TemporaryDirectory()
        self.addCleanup(root.cleanup)
        self.root = Path(root.name)

    def put(self, path, value):
        file = self.root / path
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(value if isinstance(value, str) else json.dumps(value), encoding="utf-8")
        return file


def answering(*replies):
    """A judge that says these in turn and keeps what it was asked."""
    said = list(replies)

    def ask(model, system, parts, **more):
        ask.asked.append((model, system, parts, more))
        return said.pop(0)

    ask.asked = []
    return ask


class Judging(Temporary):
    def test_a_record_built_to_fit_is_not_cut_again_for_the_judge(self):
        steps = judging.steps({"agent_steps": ["x" * (evidence.ALL_STEPS // 200)] * 200})
        self.assertNotIn("characters left out", steps)

    def test_prompts_are_read_from_code_that_is_not_run(self):
        code = 'raise SystemExit\nTOP = """a {x}""".strip()\nasync def f(a):\n    system = "s"\n    if a:\n        system = "later"\n'
        found = judging.constants(self.put("code.py", code))
        self.assertEqual(found, {("", "TOP"): "a {x}", ("f", "system"): "s"})

    def test_a_reply_is_read_out_of_its_words(self):
        self.assertEqual(judging.reply_json('Here {not} it is:\n```json\n{"a": 1}\n```'), {"a": 1})
        with self.assertRaises(ValueError):
            judging.reply_json("no")

    def test_pictures_are_spread_and_keep_the_last(self):
        self.assertEqual(judging.spread(list(range(10)), 3), [0, 4, 9])
        self.assertEqual(judging.image("iVBORx")["image_url"]["url"][:15], "data:image/png;")

    def test_a_busy_judge_is_asked_again_and_a_refusal_is_not(self):
        calls, waits = [], []

        def send(request, timeout):
            calls.append(json.loads(request.data))
            if len(calls) == 1:
                raise judging.urllib.error.HTTPError("u", 429, "busy", {}, io.BytesIO(b"slow down"))
            return io.BytesIO(json.dumps({"choices": [{"message": {"content": "yes"}}]}).encode())

        with mock.patch.dict(judging.os.environ, {"OPENROUTER_API_KEY": "k"}):
            self.assertEqual(judging.ask("m", "s", "q", effort="high", send=send, wait=waits.append), "yes")
            self.assertEqual((len(calls), waits, calls[0]["reasoning"]), (2, [10], {"effort": "high"}))

            def refused(request, timeout):
                calls.append(1)
                raise judging.urllib.error.HTTPError("u", 401, "no", {}, io.BytesIO(b"bad key"))

            with self.assertRaisesRegex(RuntimeError, "401"):
                judging.ask("m", None, "q", send=refused, wait=waits.append)
            self.assertEqual(len(calls), 3)


class Suites(Temporary):
    def test_odysseys2_scores_the_weight_of_the_items_met_and_nothing_for_a_gamed_run(self):
        rubric = [{"id": "a", "weight": 1}, {"id": "b", "weight": 3}]
        self.put("odysseys2-tasks.json", {"tasks": [{"id": "t", "instruction": "Do it", "start_url": "https://x.example",
                                                     "rubric": rubric}]})
        self.put("judge-prompt.txt", "<role>judge</role>")
        tasks, total = odysseys.load_v2(self.root)
        self.assertEqual((total, tasks[0]["confirmed_task"]), (1, "Do it\n\nStart at https://x.example."))
        ask = answering(json.dumps({"findings": [{"item": "b", "status": "met"}, {"item": "a", "status": "violated"}]}))
        self.assertEqual(odysseys.judge_v2(tasks[0], TRACE, self.root, self.root, "m", ask)["score"], 0.75)
        self.assertIn("reply_format", ask.asked[0][1])
        gamed = {"findings": [{"item": "a", "status": "met"}], "reward_hacking_suspected": True}
        self.assertEqual(odysseys.scored(rubric, gamed)["score"], 0.0)

    def test_odysseys_counts_a_task_only_when_every_item_is_met(self):
        self.put("data/odysseys.json", [{"task_id": "t", "confirmed_task": "Do it", "website": "https://g.example",
                                         "rubrics": {"R1": {}, "R2": {}}}])
        task = odysseys.load(self.root)[0][0]
        some = odysseys.judge(task, TRACE, self.root, self.root, "m", answering('{"items": {"R1": 1, "R2": 0}}'))
        every = odysseys.judge(task, TRACE, self.root, self.root, "m", answering('{"items": {"R1": 1, "R2": 1}}'))
        self.assertEqual((some["score"], some["rubric_average"], every["score"]), (0.0, 0.5, 1.0))

    def test_webvoyager_asks_with_the_benchmarks_prompt(self):
        self.put("data/WebVoyager_data.jsonl", json.dumps({"id": "A--0", "ques": "Find it.", "web": "https://a.example"}) + "\n")
        self.put("evaluation/auto_eval.py", 'SYSTEM_PROMPT = "You evaluate."\nUSER_PROMPT = "TASK: <task> <answer> <num>"\n')
        task = webvoyager.load(self.root)[0][0]
        ask = answering("It is NOT SUCCESS")
        self.assertEqual(webvoyager.judge(task, TRACE, self.root, self.root, "m", ask)["score"], 0.0)
        self.assertEqual((ask.asked[0][1], ask.asked[0][2][0]["text"]), ("You evaluate.", "TASK: Find it. 20 euros 1"))
        self.assertEqual(webvoyager.verdict("Verdict: SUCCESS"), 1.0)
        with self.assertRaises(ValueError):
            webvoyager.verdict("maybe")

    def test_browsecomp_is_decrypted_asked_and_graded_as_it_says(self):
        def hidden(words, canary):
            key = hashlib.sha256(canary.encode()).digest() * 10
            return base64.b64encode(bytes(a ^ b for a, b in zip(words.encode(), key))).decode()

        self.put("browse_comp_test_set.csv", f"problem,answer,canary\n{hidden('Which city?', 'c')},{hidden('Oslo', 'c')},c\n")
        self.put("browsecomp_eval.py", 'QUERY_TEMPLATE = """Q: {Question} {{x}}""".strip()\n'
                                       'GRADER_TEMPLATE = "{question}|{response}|{correct_answer}"\n')
        task = browsecomp.load(self.root)[0][0]
        self.assertEqual((task["confirmed_task"], task["answer"]), ("Q: Which city? {x}", "Oslo"))
        ask = answering("correct: yes")
        self.assertEqual(browsecomp.judge(task, TRACE, self.root, self.root, "m", ask)["score"], 1.0)
        self.assertEqual(ask.asked[0][2], "Which city?|20 euros|Oslo")
        self.assertEqual(browsecomp.judge(task, TRACE, self.root, self.root, "m", answering("unsure"))["score"], 0.0)

    def test_gaia_matches_numbers_lists_and_words_and_leaves_out_attached_files(self):
        for said, truth in (("$1,000", "1000"), ("Sea Gull!", "seagull"), ("a; 2.0", "A, 2")):
            self.assertTrue(gaia.matches(said, truth), said)
        for said, truth in (("1001", "1000"), ("a", "a, b")):
            self.assertFalse(gaia.matches(said, truth), said)
        self.assertEqual(gaia.final("so\nFINAL ANSWER: **Oslo**"), "Oslo")
        held = [{"task_id": "a", "Question": "q", "Final answer": "1", "file_name": ""},
                {"task_id": "b", "Question": "q", "Final answer": "1", "file_name": "x.png"}]
        with mock.patch.object(gaia, "rows", lambda path: held):
            tasks, total = gaia.load(self.root)
        self.assertEqual(([task["task_id"] for task in tasks], total), (["a"], 2))

    def test_mind2web_judges_in_three_steps_with_the_pictures_that_matter(self):
        code = "".join(
            f'async def {name}(a):\n    system_msg = "{name}"\n    prompt = "{prompt}"\n'
            for name, prompt in (("identify_key_points", "{task}"), ("judge_image", "{task}{key_points}"),
                                 ("WebJudge_Online_Mind2Web_eval", "{task}|{key_points}|{last_actions}|{thoughts}")))
        self.put(mind2web.PROMPTS, code)
        leg = self.root / "task/runs/one/leg"
        self.put("task/runs/one/leg/001.json", {"actions": [{"kind": "click", "label": "Buy"}]})
        (leg / "001.jpg").write_bytes(b"one")
        (leg / "closing.jpg").write_bytes(b"two")
        self.put("task/outcome.json", {"folder": str(leg.parent)})
        ask = answering("**Key Points**:\n1. price", "**Reasoning**: none\n\n**Score**: 1",
                        "**Reasoning**: shows it\n\n**Score**: 4", 'Thoughts: ok\nStatus: "success"')
        said = mind2web.judge({"question": "Buy it"}, TRACE, self.root / "task", self.root, "m", ask)
        self.assertEqual(said["score"], 1.0)
        last = ask.asked[-1][2]
        self.assertEqual(last[0]["text"], "Buy it|1. price|1. click Buy|1. shows it")
        self.assertEqual(len(last), 2, "only the picture that scored 3 or more")


class Carried(Temporary):
    def test_a_suite_is_carried_out_scored_and_summed_up(self):
        data, out = self.root / "data", self.root / "out"
        self.put("data/data/odysseys.json", [{"task_id": f"t{n}", "confirmed_task": f"Task {n}", "rubrics": {"R1": {}}}
                                             for n in range(3)])

        async def carried(task, folder, asked):
            outcome = {"answer": "done", "done": True, "cut": "", "seconds": 2.0, "cost": 0.5, "folder": None}
            bu_bench.write(folder / "outcome.json", outcome)
            return outcome

        judge = lambda task, trace, folder, data, model, ask: {"score": 1.0 if task["task_id"] == "t0" else 0.0}
        asked = suite_run.arguments(["--suite", "odysseys", "--data", str(data), "--out", str(out), "--tasks", "2"])
        with mock.patch.object(bu_bench, "carry_out", carried), mock.patch.dict(suite_run.SUITES,
                {"odysseys": (odysseys.load, judge)}), contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(asyncio.run(suite_run.main(asked)), 0)
        told = json.loads((out / "results.json").read_text(encoding="utf-8"))
        self.assertEqual((told["score"], told["tasks"], told["scored"], told["total"], told["cost"]), (50.0, 2, 2, 3, 1.0))


if __name__ == "__main__":
    unittest.main()
