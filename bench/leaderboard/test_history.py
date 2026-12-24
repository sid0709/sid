"""The record of the runs that goes into the repository holds no task's words.

    python -B -m unittest discover -s bench/leaderboard
"""

import contextlib
import io
import json
import tempfile
import unittest
from pathlib import Path

import history


class History(unittest.TestCase):
    def test_a_run_is_written_with_its_rulings_and_without_what_was_asked_or_answered(self):
        with tempfile.TemporaryDirectory() as root:
            run = Path(root, "runs", "20260101-000000-web")
            run.mkdir(parents=True)
            (run / "run.json").write_text(json.dumps({"id": run.name, "suite": "web", "state": "done", "settings": {"tasks": 2, "ids": ["a", "b"]}}))
            results = [{"task_id": "a", "score": 0.0, "cost": 0.5, "seconds": 2.0, "done": True, "cut": "", "answer": "SECRET", "adjusted": [{"en": "SECRET"}]},
                       {"task_id": "b", "error": "RuntimeError: C:/Users/someone/SECRET"}]
            (run / "results.json").write_text(json.dumps({"driving": "m", "results": results}))
            (run / "review.json").write_text(json.dumps({"a": {"score": 1, "why": {"en": "the judge's error"}}}))
            with contextlib.redirect_stdout(io.StringIO()):
                history.main(run.parent, Path(root, "history"))
            text = Path(root, "history", f"{run.name}.json").read_text(encoding="utf-8")
            kept = json.loads(text)
            self.assertNotIn("SECRET", text)
            self.assertEqual((kept["score"], kept["ended"], kept["cost"], kept["asked"]), (100.0, 2, 0.5, {"tasks": 2}))
            self.assertEqual((kept["results"][0]["judged"], kept["results"][0]["reworded"], kept["results"][1]["error"]), (0.0, True, "RuntimeError"))


if __name__ == "__main__":
    unittest.main()
