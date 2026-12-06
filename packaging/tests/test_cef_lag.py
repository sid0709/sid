"""Tests for packaging/cef_lag.py, including the check of the codec-enabled build."""
import io
import json
import tempfile
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest import mock

from support import add_path, load

add_path("packaging")
lag = load("sid_cef_lag", "packaging/cef_lag.py")


def index(platform, *versions):
    return {platform: {"versions": [{"cef_version": version, "channel": "stable", "chromium_version": "158.0.8127.108",
                                      "files": [{"type": "minimal", "name": "x", "sha1": "0" * 40}]} for version in versions]}}


class CodecReportTests(unittest.TestCase):
    PINNED = "158.0.7"

    def report(self, codec_versions, latest="160.0.4+gabc+chromium-160.0.1.1", max_lag=2):
        codecs = index("macosarm64", *codec_versions)
        return lag.codecs_report(codecs, "macosarm64", "minimal", self.PINNED, {"cef_version": latest}, max_lag, "the index")

    def test_the_pinned_build_one_cef_release_behind_is_fine(self):
        lines, problem = self.report(["158.0.7+g8900448+chromium-158.0.8127.108"])
        self.assertFalse(problem, lines)
        self.assertIn("It is the pinned version.", lines)

    def test_a_build_older_than_the_pin_is_a_problem(self):
        lines, problem = self.report(["156.0.31+gabc+chromium-156.0.8078.100"])
        self.assertTrue(problem)
        self.assertTrue(any("cannot find its SDK" in line for line in lines), lines)

    def test_a_build_newer_than_the_pin_says_to_move_the_pin(self):
        lines, problem = self.report(["160.0.4+gabc+chromium-160.0.1.1"], latest="160.0.4+gabc+chromium-160.0.1.1")
        self.assertTrue(problem)
        self.assertTrue(any("move the pin" in line for line in lines), lines)

    def test_too_far_behind_the_newest_stable_is_a_problem(self):
        lines, problem = self.report(["158.0.7+g8900448+chromium-158.0.8127.108"], latest="162.0.1+gabc+chromium-162.0.1.1")
        self.assertTrue(problem)
        self.assertTrue(any("Build a newer one" in line for line in lines), lines)
        self.assertFalse(self.report(["158.0.7+g8900448+chromium-158.0.8127.108"], latest="160.0.4+gabc+chromium-160.0.1.1")[1])

    def test_an_index_without_the_platform_is_a_problem(self):
        lines, problem = lag.codecs_report(index("windows64", "158.0.7+g1+chromium-158.0.1.1"), "macosarm64", "minimal", self.PINNED,
                                           {"cef_version": "158.0.7+g1+chromium-158.0.1.1"}, 2)
        self.assertTrue(problem)

    def test_the_command_line_reads_saved_indexes(self):
        with tempfile.TemporaryDirectory() as folder:
            spotify = Path(folder) / "spotify.json"
            spotify.write_text(json.dumps(index("macosarm64", "158.0.7+g8900448+chromium-158.0.8127.108", "160.0.4+gabc+chromium-160.0.1.1")))
            codecs = Path(folder) / "codecs.json"
            codecs.write_text(json.dumps(index("macosarm64", "158.0.7+g8900448+chromium-158.0.8127.108")))
            out = io.StringIO()
            with redirect_stdout(out), mock.patch.object(lag.sys, "argv", ["cef_lag.py", "--max-lag", "2", "--index", str(spotify), "--codecs", str(codecs)]):
                code = lag.main()
            self.assertEqual(code, 0, out.getvalue())
            self.assertIn("Codec-enabled CEF 158.0.7", out.getvalue())
            codecs.write_text(json.dumps(index("macosarm64", "156.0.31+gabc+chromium-156.0.1.1")))
            out = io.StringIO()
            with redirect_stdout(out), mock.patch.object(lag.sys, "argv", ["cef_lag.py", "--max-lag", "2", "--index", str(spotify), "--codecs", str(codecs)]):
                self.assertEqual(lag.main(), 1)


if __name__ == "__main__":
    unittest.main()
