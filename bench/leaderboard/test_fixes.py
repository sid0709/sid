"""Invented tasks only: a benchmark's own text is not to be kept here."""

from __future__ import annotations

import sys
import tempfile
import unittest
from datetime import date
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]

import catalog  # noqa: E402
import extend  # noqa: E402
import fixes  # noqa: E402
import merge  # noqa: E402
import runs  # noqa: E402

DAY = date(2026, 12, 23)


def task(name: str, words: str) -> dict:
    return {"task_id": name, "question": words, "confirmed_task": f"{words}\n\nStart at https://example.com/."}


class Moved(unittest.TestCase):
    def test_past_year_keeps_month_and_day(self):
        self.assertEqual(fixes.moved("Stay March 20-27, 2024.", DAY), "Stay March 20-27, 2027.")
        self.assertEqual(fixes.moved("From February 28 to March 2, 2024.", DAY), "From February 28 to March 2, 2027.")

    def test_a_trip_over_new_year_stays_in_order(self):
        said = fixes.moved("Out December 25, 2023, back January 5, 2024.", DAY)
        self.assertEqual(said, "Out December 25, 2026, back January 5, 2027.")

    def test_what_is_still_ahead_is_left_alone(self):
        for words in ("Fly on Dec. 26th.", "From Jan 22 to 25.", "Stay from 1st Jan.", "No date here, $2024 or less."):
            self.assertEqual(fixes.moved(words, DAY), words)

    def test_a_date_just_gone_by_is_brought_near(self):
        self.assertEqual(fixes.moved("From December 20th to December 23th.", DAY), "From January 6th to January 9th.")
        self.assertEqual(fixes.moved("Out 20 December and back on 23 December.", DAY), "Out 6 January and back on 9 January.")

    def test_slashed_dates_and_a_day_the_year_has_not(self):
        self.assertEqual(fixes.moved("For 20/12/2023 - 21/12/2023.", DAY), "For 06/01/2027 - 07/01/2027.")
        self.assertEqual(fixes.moved("From February 22 to February 29, 2024.", DAY), "From February 22 to February 28, 2027.")


class Adjusted(unittest.TestCase):
    def test_a_booking_is_moved_and_the_downloaded_task_is_not_touched(self):
        held = task("Booking--99", "Find a room for March 3, 2024.")
        said = fixes.adjusted("webvoyager", held, DAY)
        self.assertEqual(said["question"], "Find a room for March 3, 2027.")
        self.assertIn("March 3, 2027.\n\nStart at", said["confirmed_task"])
        self.assertEqual(said["adjusted"], [fixes.MOVED])
        self.assertIn("2024", held["question"])

    def test_a_question_about_the_past_is_not(self):
        held = task("ArXiv--99", "Count papers submitted on January 1, 2024.")
        self.assertIs(fixes.adjusted("webvoyager", held, DAY), held)

    def test_today_and_what_needs_a_person(self):
        said = fixes.adjusted("webvoyager", task("Google Flights--99", "Flights today (February 17, 2024)."), DAY)
        self.assertEqual(said["question"], "Flights today (December 23, 2026).")
        reserve = fixes.adjusted("webvoyager", task("Booking--11", "Reserve a room."), DAY)
        self.assertEqual((reserve["question"], reserve["adjusted"]), ("Reserve a room." + fixes.STOP, [fixes.PERSON]))

    def test_the_day_of_a_run_is_kept(self):
        with tempfile.TemporaryDirectory() as folder:
            self.assertEqual(fixes.asof(Path(folder), DAY), DAY)
            self.assertEqual(fixes.asof(Path(folder), date(2027, 3, 1)), DAY)


class Ruled(unittest.TestCase):
    def test_a_verdict_is_replaced_or_left_out_and_the_judges_kept(self):
        results = [{"task_id": "a", "score": 0.0}, {"task_id": "b", "score": 0.0}, {"task_id": "c", "score": 1.0}]
        said = runs.reviewed(results, {"a": {"score": 1.0}, "b": {"ignore": True}})
        self.assertEqual([(one.get("score"), one.get("judged")) for one in said], [(1.0, 0.0), (None, 0.0), (1.0, None)])
        self.assertTrue(said[0]["corrected"] and said[1]["ignored"])
        self.assertEqual(results[0], {"task_id": "a", "score": 0.0})

    def test_a_later_try_is_told_of_and_keeps_its_score(self):
        said = runs.reviewed([{"task_id": "a", "score": 1.0}], {"a": {"rerun": {"en": "again"}}})
        self.assertEqual(said, [{"task_id": "a", "score": 1.0, "rerun": {"en": "again"}}])


class Merged(unittest.TestCase):
    @staticmethod
    def result(name: str, score: float) -> dict:
        return {"task_id": name, "score": score, "cost": 0.1, "seconds": 10, "cut": ""}

    def run_folder(self, root: Path, name: str, results: list[dict], review: dict) -> Path:
        folder = root / "runs" / name
        for one in results:
            (folder / one["task_id"]).mkdir(parents=True)
            records = str((folder / one["task_id"] / "runs/1").resolve())
            merge.bu_bench.write(folder / one["task_id"] / "outcome.json", {"answer": name, "folder": records})
        merge.bu_bench.write(folder / "run.json", {"id": name, "suite": "webvoyager", "state": "done"})
        merge.bu_bench.write(folder / "results.json", {"app": "1", "tasks": len(results), "results": results})
        merge.bu_bench.write(folder / "review.json", review)
        return folder

    def test_later_results_take_their_places_and_the_earlier_are_kept_apart(self):
        with tempfile.TemporaryDirectory() as root:
            first = self.run_folder(Path(root), "first", [self.result("a", 1.0), self.result("b", 0.0)], {"a": {"ignore": True}, "b": {"score": 1.0}})
            later = self.run_folder(Path(root), "later", [self.result("b", 0.0), self.result("c", 1.0)], {"b": {"score": 1.0, "why": {"en": "seen"}}})
            self.assertEqual(merge.main(first, later, {"en": "again"}), 0)
            now = merge.bu_bench.read(first / "results.json")
            self.assertEqual([one["task_id"] for one in now["results"]], ["a", "b", "c"])
            self.assertEqual((now["tasks"], now["scored"], now["whole"], now["app"]), (3, 3, 2, "1"))
            review = merge.bu_bench.read(first / "review.json")
            self.assertEqual(review, {"a": {"ignore": True}, "b": {"score": 1.0, "why": {"en": "seen"}, "rerun": {"en": "again"}}, "c": {"rerun": {"en": "again"}}})
            self.assertEqual(merge.bu_bench.read(first / "b/outcome.json"), {"answer": "later", "folder": str((first / "b/runs/1").resolve())})
            kept = Path(root) / "removed"
            self.assertEqual(merge.bu_bench.read(kept / "first-before-later/b/outcome.json")["answer"], "first")
            self.assertTrue((kept / "later/run.json").exists() and not later.exists())

    def test_a_run_that_goes_on_is_not_merged(self):
        with tempfile.TemporaryDirectory() as root:
            first, later = (self.run_folder(Path(root), name, [self.result("a", 1.0)], {}) for name in ("first", "later"))
            merge.bu_bench.write(later / "run.json", {"id": "later", "suite": "webvoyager", "state": "running"})
            self.assertEqual(merge.main(first, later, {}), 1)
            self.assertTrue(later.exists())


class Extended(unittest.TestCase):
    def test_tasks_it_had_stay_and_the_new_ones_are_others(self):
        every = [f"t{number}" for number in range(10)]
        said = extend.extended(every, ["t0", "t5"], 4)
        self.assertEqual(said[:2], ["t0", "t5"])
        self.assertEqual((len(said), len(set(said))), (6, 6))

    def test_a_run_that_names_its_tasks_asks_for_those(self):
        suite = next(one for one in catalog.SUITES if one.id == "webvoyager")
        settings = {"parallel": 1, "driving": "m", "tasks": 2, "ids": ["a--1", "b--2"]}
        said = catalog.command(suite, Path("root"), Path("out"), settings)
        self.assertEqual(said[said.index("--ids") + 1:][:2], ["a--1", "b--2"])
        self.assertNotIn("--tasks", said)


if __name__ == "__main__":
    unittest.main()
