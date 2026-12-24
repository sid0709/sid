"""`python -B -m unittest discover -s bench/leaderboard` from the repository."""

import json
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))

import boards  # noqa: E402
import make_design  # noqa: E402
import tokens  # noqa: E402

CRATE = make_design.REPOSITORY / "crates/design-tokens"
# Rows and the sum of their scores, as worked out in the browser from each source's own file.
READ = {
    "bu": (40, 2657.7), "webvoyager": (24, 1946.62), "browsecomp": (104, 5673.98), "webarena": (52, 1611.0),
    "odysseys": (44, 1821.2), "gaia": (21, 1839.73),
}
RUN = {"driving": "~x/y", "tasks": 3, "scored": 3, "score": 66.7, "results": [{"task_id": "t", "error": "SECRET TASK TEXT"}]}


class Published(unittest.TestCase):
    def setUp(self):
        self.boards = {board["id"]: board for board in boards.load()["boards"]}

    def test_the_rows_read_are_all_there_with_their_scores(self):
        for name, (count, total) in READ.items():
            rows = [row for row in self.boards[name]["rows"] if "test" not in row]
            self.assertEqual(len(rows), count, name)
            self.assertAlmostEqual(sum(row["score"] for row in rows), total, places=2, msg=name)

    def test_the_costs_and_times_of_bu_bench_add_up(self):
        rows = [row for row in self.boards["bu"]["rows"] if "test" not in row]
        self.assertAlmostEqual(sum(row["cost"] for row in rows), 54.2005, places=4)
        self.assertAlmostEqual(sum(row["minutes"] for row in rows), 552, places=1)

    def test_every_row_names_a_model_or_a_harness_and_a_percentage(self):
        for name, board in self.boards.items():
            for row in board["rows"]:
                self.assertTrue(row["model"] not in ("", "n/a") or row["harness"] not in ("", "n/a"), f"{name}: {row}")
                self.assertTrue(0 <= row["score"] <= 100, f"{name}: {row}")

    def test_every_extra_column_a_board_names_is_in_its_rows(self):
        for name, board in self.boards.items():
            for key, _ in board.get("extras", []):
                self.assertTrue(any(key in row for row in board["rows"]), f"{name}: {key}")

    def test_a_maker_is_found_by_name(self):
        self.assertEqual(boards.provider({"model": "", "harness": "Claude Code + GBOX MCP"}), "anthropic")
        self.assertEqual(boards.provider({"model": "GPT-4o", "harness": "Browser Use"}), "openai")
        self.assertEqual(boards.provider({"model": "", "harness": "Browser Use"}), "browseruse")
        self.assertEqual(boards.provider({"model": "", "harness": "Surfer 2", "org": "H Company"}), "other")

    def test_browser_use_pi_has_its_harness_and_its_model(self):
        rows = self.boards["ody-harness"]["rows"]
        self.assertEqual((rows[0]["harness"], rows[0]["model"]), ("Browser Use Pi", "GPT-5.6 Luna"))
        for row in rows:
            self.assertTrue(row["harness"] and row["model"], row)
        for row in self.boards["ody-agents"]["rows"]:
            self.assertEqual(row["harness"], "BrowserCode")

    def test_a_makers_own_result_stands_in_its_benchmark_and_says_so(self):
        self.assertFalse([name for name in self.boards if name.startswith("inhouse")])
        for name, board in self.boards.items():
            for row in board["rows"]:
                if "test" in row:
                    self.assertTrue(row["selfReported"] and row["unranked"] and row["source"].startswith("https://"), f"{name}: {row}")
        aside = [row for row in self.boards["m2w-human"]["rows"] if row["harness"] == "Aside"]
        self.assertEqual((aside[0]["score"], aside[0]["selfReported"], aside[0]["unranked"]), (99.0, True, True))

    def test_every_benchmark_is_explained_in_both_languages(self):
        published = boards.load()
        for board in published["boards"]:
            family = published["families"][board["family"]]
            self.assertTrue(family["ko"] and family["source"].startswith("https://"), board["family"])
            for words in (family["en"], family["ko_text"]):
                self.assertEqual(sorted(words), ["answer", "measured", "task", "what"], board["family"])
                self.assertTrue(all(words.values()), board["family"])
            korean = board["ko"]
            self.assertTrue(korean["label"] and korean["metric"] and korean["about"], board["id"])
            self.assertEqual(set(korean.get("extras", {})), {key for key, _ in board.get("extras", [])}, board["id"])
            self.assertEqual("warning" in korean, "warning" in board, board["id"])

    def test_a_short_line_is_refused(self):
        with self.assertRaises(ValueError):
            boards.parsed("name|score\nonly a name\n")


@unittest.skipUnless((CRATE / "src/themes.rs").is_file(), "the sid checkout is not beside this one")
class Design(unittest.TestCase):
    def build(self, folder: Path, results: bool = False) -> str:
        fonts = folder / "fonts.json"
        fonts.write_text(json.dumps({"400": "/_blob/a", "700": "/_blob/b"}), encoding="utf-8")
        given = ["--out", str(folder / "out"), "--fonts", str(fonts)]
        if results:
            run = folder / "first" / "results.json"
            run.parent.mkdir()
            run.write_text(json.dumps({**RUN, "harness": "</script><b>"}), encoding="utf-8")
            given += ["--results", str(run.parent)]
        make_design.main(make_design.arguments(given))
        return (folder / "out/project/Main.dc.html").read_text(encoding="utf-8")

    def test_the_tokens_are_sids(self):
        themes = (CRATE / "src/themes.rs").read_text(encoding="utf-8")
        light, dark = tokens.theme(themes, "LIGHT"), tokens.theme(themes, "DARK")
        self.assertEqual(light["card"], "rgb(255 255 255)")
        self.assertEqual(light["hairline"], "rgb(5 54 89 / 0.08)")
        self.assertEqual(dark["card"], "rgb(39 36 32)")
        self.assertEqual(set(light), set(dark))
        self.assertEqual(light["card-edge"], "0 0 0 1px rgb(5 54 89 / 0.08), 0 1px 2px rgb(0 0 0 / 0.04)")

    def test_every_token_the_style_uses_is_defined(self):
        defined = set(re.findall(r"(--ax-[\w-]+):", tokens.rules(CRATE)))
        used = set(re.findall(r"var\((--ax-[\w-]+)\)", (HERE / "design/style.css").read_text(encoding="utf-8")))
        self.assertEqual(used - defined, set())

    def test_the_artboard_holds_the_run_and_none_of_its_task_text(self):
        with tempfile.TemporaryDirectory() as folder:
            text = self.build(Path(folder), results=True)
        self.assertNotIn("/*{{", text)
        self.assertNotIn("SECRET TASK TEXT", text)
        self.assertEqual(text.count("</script>"), 2)  # support.js and the logic
        self.assertIn("url(/_blob/a)", text)
        self.assertNotIn("data:font", text)

    def test_the_summary_kept_is_the_one_the_page_keeps(self):
        listed = re.search(r"const SUMMARY = \[(.*?)\];", (HERE / "model.js").read_text(encoding="utf-8"), re.S)
        self.assertEqual(tuple(re.findall(r"'(\w+)'", listed.group(1))), make_design.SUMMARY)

    @unittest.skipUnless(shutil.which("node"), "node is not installed")
    def test_the_artboard_fills_every_hole_on_every_board(self):
        with tempfile.TemporaryDirectory() as folder:
            self.build(Path(folder))
            page = Path(folder) / "out/project/Main.dc.html"
            done = subprocess.run(["node", str(HERE / "test_design.js"), str(page)], capture_output=True, text=True, encoding="utf-8")
        self.assertEqual(done.returncode, 0, done.stderr)


if __name__ == "__main__":
    unittest.main()
